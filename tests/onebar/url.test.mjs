import test from 'node:test';
import assert from 'node:assert/strict';
import http from 'node:http';
import zlib from 'node:zlib';
import { spawn } from 'node:child_process';
import { noise, DEFAULTS, SCALE } from './helpers.mjs';
import { weighUrl } from '../../skills/onebar/scripts/weigh.mjs';

function serve(handler) {
  return new Promise((resolve) => {
    const server = http.createServer(handler);
    server.listen(0, '127.0.0.1', () => resolve({ server, origin: `http://127.0.0.1:${server.address().port}` }));
  });
}
const stop = (s) => new Promise((r) => { s.closeAllConnections(); s.close(r); });

const CSS = 'body{font:16px system-ui}'.repeat(40);
const JS = 'console.log(1);'.repeat(40);

test('a live page is weighed by the bytes the server actually sends', async (t) => {
  const third = await serve((req, res) => { res.setHeader('content-type', 'image/webp'); res.end(noise(700)); });
  let html;
  const main = await serve((req, res) => {
    const url = req.url.split('?')[0];
    if (url === '/') {
      res.writeHead(200, { 'content-type': 'text/html', 'content-encoding': 'gzip' });
      res.end(zlib.gzipSync(html));
    } else if (url === '/s.css') {
      res.writeHead(200, { 'content-type': 'text/css' }); // served uncompressed: counted as sent
      res.end(CSS);
    } else if (url === '/old.js') {
      res.writeHead(302, { location: '/new.js' }); res.end();
    } else if (url === '/new.js') {
      res.writeHead(200, { 'content-type': 'text/javascript', 'content-encoding': 'br' });
      res.end(zlib.brotliCompressSync(JS));
    } else if (url === '/gone.png') {
      res.writeHead(404); res.end('nope');
    } else if (url === '/hang.png') {
      // never answers
    } else { res.writeHead(404); res.end(); }
  });
  t.after(() => Promise.all([stop(main.server), stop(third.server)]));
  html = `<!doctype html><link rel="stylesheet" href="/s.css"><script src="old.js"></script>
    <img src="gone.png"><img src="/hang.png"><img src="${third.origin}/pic.webp"><img loading="lazy" src="/later.webp">`;

  const report = await weighUrl(`${main.origin}/`, { ...DEFAULTS, timeout: 400 });
  const p = report.pages[0];
  const by = (suffix) => p.files.find((f) => f.path.endsWith(suffix));
  assert.equal(by('/').bytes, zlib.gzipSync(html).length);
  assert.equal(by('/s.css').bytes, CSS.length);
  assert.equal(by('/new.js').bytes, zlib.brotliCompressSync(JS).length);
  assert.equal(by('/pic.webp').bytes, 700);
  assert.equal(by('/pic.webp').thirdParty, true);
  assert.equal(by('/s.css').thirdParty, false);
  assert.equal(p.requests, 4);
  assert.equal(p.bytes, zlib.gzipSync(html).length + CSS.length + zlib.brotliCompressSync(JS).length + 700);
  const missing = p.problems.filter((x) => x.type === 'missing').map((x) => x.detail).sort();
  assert.equal(missing.length, 2);
  assert.match(missing[0], /gone\.png.*404/);
  assert.match(missing[1], /hang\.png.*timed out/);
  assert.equal(p.deferred.length, 1);
  assert.equal(p.pass, false);
});

test('css fetched from a live site is followed for imports and fonts', async (t) => {
  const main = await serve((req, res) => {
    if (req.url === '/') { res.setHeader('content-type', 'text/html'); res.end('<link rel="stylesheet" href="/css/a.css">'); }
    else if (req.url === '/css/a.css') { res.setHeader('content-type', 'text/css'); res.end('@import "b.css"; @font-face{font-family:F;src:url(../f.woff2)}'); }
    else if (req.url === '/css/b.css') { res.setHeader('content-type', 'text/css'); res.end('p{}'); }
    else if (req.url === '/f.woff2') { res.end(noise(900)); }
    else { res.writeHead(404); res.end(); }
  });
  t.after(() => stop(main.server));
  const p = (await weighUrl(`${main.origin}/`, DEFAULTS)).pages[0];
  assert.equal(p.requests, 4);
  assert.equal(p.pass, true);
  assert.deepEqual(p.problems, []);
});

test('an unreachable page is an error, and the CLI exits 2', async (t) => {
  await assert.rejects(weighUrl('http://127.0.0.1:1/', { ...DEFAULTS, timeout: 400 }), /could not load/i);
  const main = await serve((req, res) => { res.writeHead(500); res.end(); });
  t.after(() => stop(main.server));
  const code = await new Promise((resolve) => {
    spawn(process.execPath, [SCALE, `${main.origin}/`], { stdio: 'ignore' }).on('close', resolve);
  });
  assert.equal(code, 2);
});
