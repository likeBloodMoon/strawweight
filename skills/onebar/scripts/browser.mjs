// onebar's browser mode: opens a page in Chrome or Edge, on a phone-sized screen with an
// empty cache, and lists what it fetches before anyone touches it. It sees what reading
// files can't: what scripts load, and which lazy pictures load at once.
// No dependencies. It talks to the browser over a pipe, so no port is opened for it.

import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { spawn } from 'node:child_process';

/** The network has to be this quiet, for this long, before the page counts as loaded. */
const QUIET_MS = 750;
const DEFAULT_TIMEOUT_MS = 30_000;

// ---------------------------------------------------------------- finding a browser

function candidates() {
  if (process.platform === 'win32') {
    const roots = [process.env.PROGRAMFILES, process.env['PROGRAMFILES(X86)'], process.env.LOCALAPPDATA].filter(Boolean);
    return ['Google\\Chrome\\Application\\chrome.exe', 'Microsoft\\Edge\\Application\\msedge.exe', 'Chromium\\Application\\chrome.exe']
      .flatMap((exe) => roots.map((root) => path.join(root, exe)));
  }
  if (process.platform === 'darwin') {
    return ['Google Chrome', 'Microsoft Edge', 'Chromium'].map((name) => `/Applications/${name}.app/Contents/MacOS/${name}`);
  }
  const names = ['google-chrome', 'google-chrome-stable', 'chromium', 'chromium-browser', 'microsoft-edge', 'microsoft-edge-stable'];
  return (process.env.PATH || '').split(':').filter(Boolean).flatMap((dir) => names.map((name) => path.join(dir, name)));
}

export function findBrowser() {
  const named = process.env.CHROME_PATH;
  if (named) {
    if (!fs.existsSync(named)) throw new Error(`CHROME_PATH names ${named}, which does not exist`);
    return named;
  }
  const found = candidates().find((file) => fs.existsSync(file));
  if (!found) throw new Error('--browser needs Chrome, Edge or Chromium, and none was found (set CHROME_PATH to where it is)');
  return found;
}

// ---------------------------------------------------------------- talking to it

class Browser {
  constructor(exe) {
    this.profile = fs.mkdtempSync(path.join(os.tmpdir(), 'onebar-browser-'));
    const args = [
      '--headless=new', '--remote-debugging-pipe', `--user-data-dir=${this.profile}`,
      '--no-first-run', '--no-default-browser-check', '--disable-extensions', '--disable-sync',
      '--disable-background-networking', '--disable-component-update', '--mute-audio',
    ];
    // Chrome refuses to start its sandbox as root, which is what most containers run as.
    if (process.platform === 'linux' && process.getuid() === 0) args.push('--no-sandbox');
    this.calls = new Map();
    this.sessions = new Map();
    this.nextId = 1;
    this.child = spawn(exe, args, { stdio: ['ignore', 'ignore', 'ignore', 'pipe', 'pipe'] });
    this.gone = new Promise((resolve) => {
      const end = (why) => {
        this.dead = new Error(`the browser stopped (${why}): ${exe}`);
        for (const { reject } of this.calls.values()) reject(this.dead);
        this.calls.clear();
        resolve();
      };
      this.child.once('error', (err) => end(err.message));
      this.child.once('exit', (code, signal) => end(signal || `exit code ${code}`));
    });
    this.child.stdio[3].on('error', () => {}); // a closed pipe is told by the exit above
    this.child.stdio[4].on('error', () => {});
    let rest = [];
    this.child.stdio[4].on('data', (chunk) => {
      let from = 0;
      for (let at = chunk.indexOf(0); at >= 0; at = chunk.indexOf(0, from)) {
        rest.push(chunk.subarray(from, at));
        this.receive(JSON.parse(Buffer.concat(rest).toString('utf8')));
        rest = [];
        from = at + 1;
      }
      rest.push(chunk.subarray(from));
    });
  }

  receive({ id, result, error, method, params, sessionId }) {
    if (id === undefined) {
      this.sessions.get(sessionId)?.(method, params, sessionId);
      return;
    }
    const call = this.calls.get(id);
    this.calls.delete(id);
    if (error) call?.reject(new Error(`${call.method}: ${error.message}`));
    else call?.resolve(result);
  }

  send(method, params = {}, sessionId) {
    if (this.dead) return Promise.reject(this.dead);
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      this.calls.set(id, { method, resolve, reject });
      this.child.stdio[3].write(`${JSON.stringify({ id, method, params, sessionId })}\0`);
    });
  }

  async close() {
    const timer = setTimeout(() => this.child.kill('SIGKILL'), 5000);
    await this.send('Browser.close').catch(() => {});
    await this.gone;
    clearTimeout(timer);
    // On Windows a file can stay locked for a moment after the browser has gone.
    try { fs.rmSync(this.profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 }); } catch { /* the system clears its temp folder */ }
  }
}

// ---------------------------------------------------------------- serving a folder

const TYPES = {
  html: 'text/html; charset=utf-8', htm: 'text/html; charset=utf-8', css: 'text/css; charset=utf-8',
  js: 'text/javascript; charset=utf-8', mjs: 'text/javascript; charset=utf-8', json: 'application/json',
  webmanifest: 'application/manifest+json', map: 'application/json', svg: 'image/svg+xml', xml: 'application/xml',
  txt: 'text/plain; charset=utf-8', csv: 'text/csv; charset=utf-8', wasm: 'application/wasm', avif: 'image/avif',
  webp: 'image/webp', png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif', ico: 'image/x-icon',
  woff2: 'font/woff2', woff: 'font/woff', ttf: 'font/ttf', otf: 'font/otf', mp4: 'video/mp4', webm: 'video/webm',
  mp3: 'audio/mpeg', ogg: 'audio/ogg', pdf: 'application/pdf',
};

/** The file a static host would answer this path with, or null. Never one outside the folder. */
function fileFor(root, urlPath) {
  let wanted;
  try { wanted = decodeURIComponent(urlPath); } catch { return null; }
  if (wanted.includes('\0')) return null;
  const base = path.join(root, path.posix.normalize(`/${wanted.replace(/\\/g, '/')}`));
  const real = [base, path.join(base, 'index.html'), `${base.replace(/[\\/]+$/, '')}.html`]
    .find((file) => fs.existsSync(file) && fs.statSync(file).isFile());
  if (!real) return null;
  const inside = path.relative(fs.realpathSync(root), fs.realpathSync(real));
  return inside.startsWith('..') || path.isAbsolute(inside) ? null : real;
}

/** A plain static host on this machine only, sending text packed the way `pack` says. */
function serve(root, pack) {
  const server = http.createServer((req, res) => {
    const file = fileFor(root, req.url.split('?')[0]);
    if (!file) { res.writeHead(404); res.end(); return; }
    const { body, encoding } = pack(fs.readFileSync(file), file);
    const type = TYPES[path.extname(file).slice(1).toLowerCase()] || 'application/octet-stream';
    res.writeHead(200, { 'content-type': type, 'content-length': body.length, ...(encoding ? { 'content-encoding': encoding } : {}) });
    res.end(req.method === 'HEAD' ? undefined : body);
  });
  return new Promise((resolve, reject) => {
    server.once('error', reject);
    server.listen(0, '127.0.0.1', () => resolve(server));
  });
}

// ---------------------------------------------------------------- weighing one page

const KINDS = { Document: 'document', Stylesheet: 'style', Script: 'script', Image: 'image', Font: 'font', Media: 'media', Fetch: 'data', XHR: 'data' };

async function openPage(browser, url, { phone, timeout, origin }) {
  const requests = new Map(); // one entry for each trip to a server
  const listeners = [];
  const open = new Set();
  let lastChange = Date.now();
  let loaded = false;
  let main = null;
  const touch = () => { lastChange = Date.now(); };

  const listen = (method, p, sessionId) => {
    const key = `${sessionId}|${p.requestId}`;
    switch (method) {
      case 'Page.loadEventFired':
        if (sessionId === main) loaded = true;
        break;
      case 'Network.requestWillBeSent': {
        if (!/^https?:/i.test(p.request.url)) break;
        const before = requests.get(key);
        // A redirect goes on under the same id. The first answer was a trip of its own.
        if (before) requests.set(`${key}|${requests.size}`, before);
        if (before) before.redirect = true;
        requests.set(key, { url: p.request.url, kind: KINDS[p.type] || 'other', bytes: 0, via: p.initiator?.url || p.documentURL });
        open.add(key);
        touch();
        break;
      }
      case 'Network.requestServedFromCache':
        requests.delete(key);
        open.delete(key);
        break;
      case 'Network.responseReceived': {
        const r = requests.get(key);
        if (r) {
          r.status = p.response.status;
          r.headers = p.response.encodedDataLength;
          const length = Object.entries(p.response.headers).find(([k]) => k.toLowerCase() === 'content-length');
          r.length = length && /^\d+$/.test(length[1]) ? Number(length[1]) : null;
          r.cached = p.response.fromDiskCache || p.response.fromServiceWorker || false;
          r.kind = KINDS[p.type] || r.kind;
        }
        if (p.type === 'EventSource') open.delete(key); // it never ends, so it can't be waited for
        break;
      }
      case 'Network.dataReceived': {
        const r = requests.get(key);
        if (r) { r.bytes += p.encodedDataLength; touch(); }
        break;
      }
      case 'Network.loadingFinished': {
        const r = requests.get(key);
        // The server's own count where it gave one, else the total less the headers. Adding
        // up the pieces is no good: for the page itself they are told as 0.
        if (r) r.bytes = r.length ?? Math.max(r.bytes, p.encodedDataLength - (r.headers || 0));
        open.delete(key);
        touch();
        break;
      }
      case 'Network.loadingFailed': {
        const r = requests.get(key);
        // A request the page itself called off is not missing, and neither is what it had received.
        if (r && !p.canceled) r.failed = p.blockedReason || p.errorText;
        open.delete(key);
        touch();
        break;
      }
      case 'Target.attachedToTarget':
        attach(p.sessionId, p.targetInfo.type).catch(() => {});
        break;
      default:
    }
  };

  // Frames from other sites and workers run apart from the page and are watched apart too.
  async function attach(sessionId, type) {
    browser.sessions.set(sessionId, listen);
    listeners.push(sessionId);
    const send = (method, params) => browser.send(method, params, sessionId);
    const ready = [send('Network.enable'), send('Target.setAutoAttach', { autoAttach: true, waitForDebuggerOnStart: true, flatten: true })];
    if (type === 'page') ready.push(send('Page.enable'));
    await Promise.all(ready.map((p) => (type === 'page' ? p : p.catch(() => {}))));
    await send('Runtime.runIfWaitingForDebugger').catch(() => {});
  }

  const { browserContextId } = await browser.send('Target.createBrowserContext');
  try {
    const { targetId } = await browser.send('Target.createTarget', { url: 'about:blank', browserContextId });
    const { sessionId } = await browser.send('Target.attachToTarget', { targetId, flatten: true });
    main = sessionId;
    await attach(sessionId, 'page');
    await browser.send('Emulation.setDeviceMetricsOverride', { width: phone.width, height: phone.height, deviceScaleFactor: phone.dpr, mobile: true }, sessionId);
    await browser.send('Emulation.setTouchEmulationEnabled', { enabled: true }, sessionId);
    const went = await browser.send('Page.navigate', { url }, sessionId);
    if (went.errorText) throw new Error(`could not load ${url}: ${went.errorText}`);

    const deadline = Date.now() + timeout;
    let stillBusy = false;
    while (!(loaded && open.size === 0 && Date.now() - lastChange >= QUIET_MS)) {
      if (browser.dead) throw browser.dead;
      if (Date.now() >= deadline) { stillBusy = true; break; }
      await new Promise((r) => setTimeout(r, 50));
    }
    return { requests: [...requests.values()], stillBusy, name: (u) => (origin && u.startsWith(`${origin}/`) ? u.slice(origin.length) : u) };
  } finally {
    for (const id of listeners) browser.sessions.delete(id);
    await browser.send('Target.disposeBrowserContext', { browserContextId }).catch(() => {});
  }
}

/** One entry per address, the way the scorecard lists files, plus what went wrong. */
function summarise(page, { requests, stillBusy, name }, { url, origin, timeout }) {
  const files = new Map();
  const outside = new Map();
  const problems = [];
  const first = requests.find((r) => r.kind === 'document' && !r.redirect);
  const home = new URL(first?.url || url).host;
  let count = 0;
  for (const r of requests) {
    if (r.cached) continue;
    // Browsers ask for this one on their own when a page names no icon. Not having it is fine.
    if (r.status === 404 && new URL(r.url).pathname === '/favicon.ico') continue;
    count++;
    const via = name(r.via || url);
    if (origin && !r.url.startsWith(`${origin}/`) && !outside.has(r.url)) outside.set(r.url, { url: r.url, via });
    if (r.failed) problems.push({ type: 'missing', detail: `${name(r.url)} (asked for by ${via}) could not be loaded: ${r.failed}` });
    else if (r.status >= 400) problems.push({ type: 'missing', detail: `${name(r.url)} (asked for by ${via}): HTTP ${r.status}` });
    const known = files.get(r.url);
    if (known) known.bytes += r.bytes;
    else files.set(r.url, { path: name(r.url), bytes: r.bytes, kind: r.kind, via: r.url === url ? null : via, ...(origin ? {} : { thirdParty: new URL(r.url).host !== home }) });
  }
  if (stillBusy) problems.push({ type: 'busy', detail: `the page was still loading after ${timeout / 1000} s, so there may be more than this` });
  return { page, bytes: 0, requests: count, files: [...files.values()], deferred: [], problems, outside: [...outside.values()] };
}

/** Open every page and return, for each, what it fetched. `root` is null for a live page. */
export async function openPages({ root, pages, phone, pack, timeout = DEFAULT_TIMEOUT_MS }) {
  const exe = findBrowser();
  const server = root === null ? null : await serve(root, pack);
  const origin = server && `http://127.0.0.1:${server.address().port}`;
  const browser = new Browser(exe);
  try {
    const out = [];
    for (const page of pages) {
      const url = server ? `${origin}/${page.split('/').map(encodeURIComponent).join('/')}` : new URL(page).href;
      const seen = await openPage(browser, url, { phone, timeout, origin });
      const result = summarise(server ? `/${page}` : page, seen, { url, origin, timeout });
      const doc = seen.requests.find((r) => r.kind === 'document' && !r.redirect);
      if (!server && doc?.status >= 400) throw new Error(`could not load ${page}: HTTP ${doc.status}`);
      out.push(result);
    }
    return out;
  } finally {
    await browser.close();
    if (server) { server.closeAllConnections?.(); server.close(); }
  }
}
