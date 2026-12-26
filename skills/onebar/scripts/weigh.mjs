#!/usr/bin/env node
// onebar scale: weighs every page of a built site (or one live URL) the way a
// phone on a weak connection would load it, and fails when a page is over budget.
// One file, no dependencies. Node 18 or newer.

import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import { fileURLToPath } from 'node:url';

const posix = path.posix;

export const DEFAULT_OPTIONS = Object.freeze({
  budget: 100_000, // bytes on the wire per page
  maxRequests: 10,
  encoding: 'gzip', // how text files are assumed to be served: gzip | br | none
  external: 'fail', // requests to other origins cannot be weighed offline: fail | warn
  ignore: [],
  overrides: {},
});

// The device every srcset, <picture> and media query is resolved for.
const PHONE = { width: 360, dpr: 2 };

// ---------------------------------------------------------------- sizes

/** "100kb", "1.5 MB", "2048" -> bytes. 1 kB = 1000 bytes, as in browser DevTools. */
export function parseSize(text) {
  const m = /^\s*(\d+(?:\.\d+)?)\s*(b|k|kb|m|mb)?\s*$/i.exec(String(text));
  if (!m) throw new Error(`not a size: "${text}" (try 100kb, 1.5mb or a number of bytes)`);
  const unit = (m[2] || 'b').toLowerCase();
  const scale = unit.startsWith('k') ? 1e3 : unit.startsWith('m') ? 1e6 : 1;
  return Math.round(Number(m[1]) * scale);
}

export function formatSize(bytes) {
  if (bytes < 1000) return `${bytes} B`;
  if (bytes < 1e6) return `${(bytes / 1e3).toFixed(1)} kB`;
  return `${(bytes / 1e6).toFixed(2)} MB`;
}

const TEXT_EXT = new Set([
  'html', 'htm', 'css', 'js', 'mjs', 'cjs', 'json', 'map', 'svg', 'xml', 'txt',
  'webmanifest', 'ttf', 'otf', 'wasm', 'csv', 'md',
]);
const FONT_EXT = new Set(['woff2', 'woff', 'ttf', 'otf', 'eot']);

const extOf = (p) => {
  const m = /\.([a-z0-9]+)$/i.exec(p.split(/[?#]/)[0]);
  return m ? m[1].toLowerCase() : '';
};

/** Bytes this file costs on the wire. Text is compressed; images, fonts and video already are. */
export function transferSize(buf, filePath, encoding = 'gzip') {
  if (encoding === 'none' || !TEXT_EXT.has(extOf(filePath))) return buf.length;
  const packed = encoding === 'br'
    ? zlib.brotliCompressSync(buf, { params: { [zlib.constants.BROTLI_PARAM_QUALITY]: 11 } })
    : zlib.gzipSync(buf, { level: 9 });
  return Math.min(buf.length, packed.length);
}

// ---------------------------------------------------------------- html

const RAW_TEXT = new Set(['script', 'style', 'noscript', 'template', 'textarea', 'title']);

/** A forgiving tag scanner: enough HTML to find what a page asks the network for. */
function* scanTags(html) {
  const n = html.length;
  let i = 0;
  while (i < n) {
    const lt = html.indexOf('<', i);
    if (lt < 0) return;
    if (html.startsWith('<!--', lt)) {
      const end = html.indexOf('-->', lt + 4);
      i = end < 0 ? n : end + 3;
      continue;
    }
    const open = /^<(\/?)([a-zA-Z][a-zA-Z0-9:-]*)/.exec(html.slice(lt, lt + 80));
    if (!open) { i = lt + 1; continue; }
    const name = open[2].toLowerCase();
    const attrs = {};
    let j = lt + open[0].length;
    let closed = false;
    while (j < n) {
      while (j < n && /[\s/]/.test(html[j])) j++;
      if (j >= n) break;
      if (html[j] === '>') { j++; closed = true; break; }
      let k = j;
      while (k < n && !/[\s=>/]/.test(html[k])) k++;
      if (k === j) { j++; continue; } // stray character
      const key = html.slice(j, k).toLowerCase();
      j = k;
      while (j < n && /\s/.test(html[j])) j++;
      let value = '';
      if (html[j] === '=') {
        j++;
        while (j < n && /\s/.test(html[j])) j++;
        const q = html[j];
        if (q === '"' || q === "'") {
          const end = html.indexOf(q, j + 1);
          if (end < 0) { j = n; break; }
          value = html.slice(j + 1, end);
          j = end + 1;
        } else {
          k = j;
          while (k < n && !/[\s>]/.test(html[k])) k++;
          value = html.slice(j, k);
          j = k;
        }
      }
      if (!(key in attrs)) attrs[key] = value;
    }
    if (!closed) return; // a tag cut off by the end of the file never reached the browser either
    if (!open[1] && RAW_TEXT.has(name)) {
      const re = new RegExp(`</${name}[\\s>/]`, 'gi');
      re.lastIndex = j;
      const end = re.exec(html);
      const text = html.slice(j, end ? end.index : n);
      const gt = end ? html.indexOf('>', end.index) : -1;
      i = gt < 0 ? n : gt + 1;
      yield { name, attrs, closing: false, text };
      continue;
    }
    yield { name, attrs, closing: Boolean(open[1]), text: '' };
    i = j;
  }
}

const toPx = (num, unit) => (unit === 'em' || unit === 'rem' ? num * 16 : num);

/** Would this media query match on the phone? Unknown conditions are assumed to match. */
export function matchesPhone(media) {
  if (!media || !media.trim()) return true;
  return media.split(',').some((query) => {
    let q = query.trim().toLowerCase();
    let negate = false;
    if (q.startsWith('not ')) { negate = true; q = q.slice(4); }
    q = q.replace(/^only\s+/, '');
    const ok = q.split(/\s+and\s+/).every((part) => {
      const c = part.trim();
      if (c === 'print' || c === 'speech') return false;
      if (c === 'screen' || c === 'all' || c === '') return true;
      let m;
      if ((m = /^\(\s*(min|max)-(?:device-)?width\s*:\s*([\d.]+)(px|em|rem)\s*\)$/.exec(c))) {
        const px = toPx(Number(m[2]), m[3]);
        return m[1] === 'min' ? PHONE.width >= px : PHONE.width <= px;
      }
      if ((m = /^\(\s*width\s*(>=|<=|>|<)\s*([\d.]+)(px|em|rem)\s*\)$/.exec(c))) {
        const px = toPx(Number(m[2]), m[3]);
        return { '>=': PHONE.width >= px, '<=': PHONE.width <= px, '>': PHONE.width > px, '<': PHONE.width < px }[m[1]];
      }
      if ((m = /^\(\s*orientation\s*:\s*(\w+)\s*\)$/.exec(c))) return m[1] === 'portrait';
      if ((m = /^\(\s*prefers-color-scheme\s*:\s*(\w+)\s*\)$/.exec(c))) return m[1] === 'light';
      if ((m = /^\(\s*(?:-webkit-)?min-(?:resolution|device-pixel-ratio)\s*:\s*([\d.]+)(dppx|x)?\s*\)$/.exec(c))) return PHONE.dpr >= Number(m[1]);
      return true;
    });
    return negate ? !ok : ok;
  });
}

/** The CSS width an image is laid out at on the phone, from its `sizes` attribute. */
function slotWidth(sizes) {
  if (!sizes) return PHONE.width;
  for (const entry of sizes.split(',')) {
    const e = entry.trim();
    const m = /^(.*?)\s*([\d.]+)(vw|px|em|rem)$/i.exec(e);
    if (!m) { if (/calc\(/i.test(e)) return PHONE.width; continue; }
    if (m[1] && !matchesPhone(m[1])) continue;
    const num = Number(m[2]);
    const unit = m[3].toLowerCase();
    return unit === 'vw' ? (PHONE.width * num) / 100 : toPx(num, unit);
  }
  return PHONE.width;
}

/** The one candidate of a srcset the phone would download. */
function pickFromSrcset(srcset, sizes) {
  const candidates = [];
  const re = /([^\s,][^\s]*)(?:\s+([\d.]+)([wx]))?\s*(?:,|$)/g;
  let m;
  while ((m = re.exec(srcset))) {
    const url = m[1].replace(/,+$/, '');
    if (url) candidates.push({ url, n: m[2] ? Number(m[2]) : 1, unit: m[3] || 'x' });
    if (m.index === re.lastIndex) re.lastIndex++;
  }
  if (!candidates.length) return null;
  const byWidth = candidates.filter((c) => c.unit === 'w');
  const pool = byWidth.length ? byWidth : candidates;
  const need = byWidth.length ? slotWidth(sizes) * PHONE.dpr : PHONE.dpr;
  const sorted = [...pool].sort((a, b) => a.n - b.n);
  return (sorted.find((c) => c.n >= need) || sorted[sorted.length - 1]).url;
}

const JS_TYPES = new Set(['', 'module', 'text/javascript', 'application/javascript', 'text/ecmascript', 'application/ecmascript']);

function parsePage(html) {
  const refs = [];
  const inline = [];
  let base = null;
  let picture = null; // { choice } while inside <picture>
  let media = null; // { lazy, taken } while inside <video>/<audio>
  let iconSeen = false;
  const push = (url, kind, extra = {}) => {
    if (url && url.trim()) refs.push({ url: url.trim(), kind, lazy: false, module: false, ...extra });
  };
  for (const tag of scanTags(html)) {
    const { name, attrs: a } = tag;
    if (tag.closing) {
      if (name === 'picture') picture = null;
      if (name === 'video' || name === 'audio') media = null;
      continue;
    }
    if ('style' in a) for (const r of extractCssRefs(a.style)) push(r.url, r.kind);
    switch (name) {
      case 'base':
        if (base === null && a.href) base = a.href.trim();
        break;
      case 'link': {
        const rel = (a.rel || '').toLowerCase().split(/\s+/);
        if (!a.href) break;
        if (rel.includes('stylesheet') && !rel.includes('alternate')) push(a.href, 'style');
        else if (rel.includes('modulepreload')) push(a.href, 'script', { module: true });
        else if (rel.includes('preload')) {
          const as = (a.as || '').toLowerCase();
          push(a.href, ['style', 'script', 'font', 'image'].includes(as) ? as : as === 'video' || as === 'audio' ? 'media' : 'other');
        } else if (rel.includes('icon') && !iconSeen) { iconSeen = true; push(a.href, 'image'); }
        break;
      }
      case 'script': {
        const type = (a.type || '').trim().toLowerCase();
        if (!JS_TYPES.has(type) || 'nomodule' in a) break;
        if (a.src) push(a.src, 'script', { module: type === 'module' });
        else {
          inline.push(tag.text || '');
          if (type === 'module') for (const r of extractJsImports(tag.text)) push(r.url, 'script', { module: true, lazy: r.lazy });
        }
        break;
      }
      case 'style':
        for (const r of extractCssRefs(tag.text)) push(r.url, r.kind);
        break;
      case 'picture':
        picture = { choice: null };
        break;
      case 'source':
        if (picture) {
          if (!picture.choice && a.srcset && matchesPhone(a.media)) picture.choice = pickFromSrcset(a.srcset, a.sizes);
        } else if (media && !media.taken && a.src) {
          media.taken = true;
          push(a.src, 'media', { lazy: media.lazy });
        }
        break;
      case 'img': {
        const lazy = (a.loading || '').toLowerCase() === 'lazy';
        const url = (picture && picture.choice) || (a.srcset && pickFromSrcset(a.srcset, a.sizes)) || a.src;
        push(url, 'image', { lazy });
        break;
      }
      case 'video':
      case 'audio':
        media = { lazy: !('autoplay' in a), taken: false };
        if (a.poster) push(a.poster, 'image');
        if (a.src) { media.taken = true; push(a.src, 'media', { lazy: media.lazy }); }
        break;
      case 'iframe':
        push(a.src, 'other', { lazy: (a.loading || '').toLowerCase() === 'lazy' });
        break;
      case 'embed':
        push(a.src, 'other');
        break;
      case 'object':
        push(a.data, 'other');
        break;
      case 'input':
        if ((a.type || '').toLowerCase() === 'image') push(a.src, 'image');
        break;
      case 'use':
      case 'image': {
        const href = a.href || a['xlink:href'];
        if (href && !href.trim().startsWith('#')) push(href, 'image');
        break;
      }
      default:
    }
  }
  return { refs, base, inline };
}

/** Everything a page's HTML asks for, resolved for a 360 px wide, 2x phone. */
export function extractRefs(html) {
  return parsePage(html).refs;
}

// ---------------------------------------------------------------- css and js

const CSS_URL = /url\(\s*(?:"([^"]*)"|'([^']*)'|([^)'"\s]*))\s*\)/gi;

/** @import targets and url() references of a stylesheet, in order. One file per @font-face. */
export function extractCssRefs(css) {
  const out = [];
  const clean = css.replace(/\/\*[\s\S]*?\*\//g, '');
  const kindOf = (url) => (FONT_EXT.has(extOf(url)) ? 'font' : extOf(url) === 'css' ? 'style' : 'image');
  const master = /@font-face\s*\{[^}]*\}|@import\s+(?:url\(\s*(?:"([^"]*)"|'([^']*)'|([^)'"\s]*))\s*\)|"([^"]*)"|'([^']*)')|url\(\s*(?:"([^"]*)"|'([^']*)'|([^)'"\s]*))\s*\)/gi;
  let m;
  while ((m = master.exec(clean))) {
    const text = m[0];
    if (/^@font-face/i.test(text)) {
      // A browser downloads one source per face: the first format it supports.
      const sources = [];
      let u;
      const re = new RegExp(CSS_URL.source, 'gi');
      while ((u = re.exec(text))) {
        const url = u[1] ?? u[2] ?? u[3];
        if (!url || /^data:/i.test(url)) continue;
        const format = /^\s*format\(\s*["']?([\w-]+)/i.exec(text.slice(re.lastIndex));
        sources.push({ url, woff2: (format && format[1].toLowerCase() === 'woff2') || extOf(url) === 'woff2' });
      }
      const pick = sources.find((s) => s.woff2) || sources[0];
      if (pick) out.push({ url: pick.url, kind: 'font' });
    } else if (/^@import/i.test(text)) {
      const url = m[1] ?? m[2] ?? m[3] ?? m[4] ?? m[5];
      if (url) out.push({ url, kind: 'style' });
    } else {
      const url = m[6] ?? m[7] ?? m[8];
      if (url && !/^data:/i.test(url)) out.push({ url, kind: kindOf(url) });
    }
  }
  return out;
}

/** Relative imports of an ES module. Static ones load with the page; import() is deferred. */
export function extractJsImports(js) {
  const out = [];
  const relative = (s) => /^(\.{1,2}\/|\/|https?:\/\/)/.test(s);
  const stat = /(?:^|[;\n\r{}])\s*(?:import|export)\s*(?:[^'"()]*?from\s*)?['"]([^'"]+)['"]/g;
  const dyn = /\bimport\s*\(\s*['"]([^'"]+)['"]\s*\)/g;
  let m;
  while ((m = stat.exec(js))) if (relative(m[1])) out.push({ url: m[1], lazy: false });
  while ((m = dyn.exec(js))) if (relative(m[1])) out.push({ url: m[1], lazy: true });
  return out;
}

/**
 * The ways a script can ask for more once it runs. A scale that reads files never sees
 * what these bring in, so the page is heavier than its scorecard says. Returns the name
 * of each way that appears in the script, in the order of this list.
 */
const RUNTIME_LOADING = [
  ['fetch', /(?:^|[^.\w$])fetch\s*\(|\b(?:window|self|globalThis)\.fetch\s*\(/],
  ['XMLHttpRequest', /\bXMLHttpRequest\b/],
  ['import() of a computed path', /\bimport\s*\(\s*(?!['"])[^)\s]/],
  ['new Image', /\bnew\s+Image\b/],
  ['createElement("script")', /createElement\s*\(\s*['"`]script['"`]\s*\)/i],
  ['createElement of an image, frame or stylesheet', /createElement\s*\(\s*['"`](?:img|iframe|link|video|audio|source|embed|object)['"`]\s*\)/i],
  ['new Worker', /\bnew\s+(?:Shared)?Worker\b|\bimportScripts\s*\(|serviceWorker\s*\.\s*register\s*\(/],
  ['new WebSocket', /\bnew\s+WebSocket\b/],
  ['new EventSource', /\bnew\s+EventSource\b/],
  ['sendBeacon', /\.sendBeacon\s*\(/],
];

/** A fetch that sends something (a form, a beacon of its own) brings no page weight in. */
const SENDS = /\bmethod\s*:\s*['"`](?:post|put|patch|delete)['"`]/i;

/**
 * What stands between a call's brackets, given the text right after its opening one.
 * Brackets inside are matched and quoted text is left out, so neither a bracket in a
 * string nor the next call's options are taken for part of this one.
 */
function callArguments(js) {
  let depth = 1;
  let out = '';
  for (let i = 0; i < js.length && i < 4000; i++) {
    const c = js[i];
    if (c === '"' || c === "'" || c === '`') {
      let j = i + 1;
      while (j < js.length && js[j] !== c) j += js[j] === '\\' ? 2 : 1;
      // keep the quotes and short words such as a method's name; drop long text
      const inner = js.slice(i + 1, j);
      out += c + (/^[a-z]{1,8}$/i.test(inner) ? inner : '') + c;
      i = j;
      continue;
    }
    if (c === '(' || c === '{' || c === '[') depth++;
    else if (c === ')' || c === '}' || c === ']') {
      depth--;
      if (depth === 0) return out;
    }
    out += c;
  }
  return out;
}

export function findRuntimeLoading(js) {
  return RUNTIME_LOADING.filter(([name, re]) => {
    if (name !== 'fetch') return re.test(js);
    // Every fetch call is looked at: one that loads is enough.
    const each = new RegExp(re.source, 'g');
    for (let m = each.exec(js); m; m = each.exec(js)) {
      if (!SENDS.test(callArguments(js.slice(m.index + m[0].length)))) return true;
    }
    return false;
  }).map(([name]) => name);
}

/** Several inline scripts on one page are named once; files keep their order. */
function mergeRuntime(found) {
  const byPlace = new Map();
  for (const { names, where } of found) {
    const seen = byPlace.get(where) || [];
    for (const n of names) if (!seen.includes(n)) seen.push(n);
    byPlace.set(where, seen);
  }
  return [...byPlace].map(([where, names]) => ({ names, where })).sort((a, b) => (a.where === 'the page itself') - (b.where === 'the page itself') || (a.where < b.where ? -1 : a.where > b.where ? 1 : 0));
}

/** One warning for a page whose scripts load more while they run, or nothing. */
function runtimeProblem(found) {
  if (!found.length) return null;
  const list = found.map(({ names, where }) => `${names.join(', ')} in ${where}`).join('; ');
  return { type: 'runtime', detail: `scripts ask for more while the page runs (${list}). That weight is not counted here: check this page in a browser's network panel too` };
}

/** Problems that are told but do not fail a page. */
const isWarning = (problem, external) => problem.type === 'runtime' || (problem.type === 'external' && external !== 'fail');

// ---------------------------------------------------------------- weighing a folder

function globToRegExp(glob) {
  let re = '';
  for (let i = 0; i < glob.length; i++) {
    const c = glob[i];
    if (c === '*') {
      if (glob[i + 1] === '*') {
        i++;
        if (glob[i + 1] === '/') { i++; re += '(?:.*/)?'; } else re += '.*';
      } else re += '[^/]*';
    } else if (c === '?') re += '[^/]';
    else re += c.replace(/[.+^${}()|[\]\\]/g, '\\$&');
  }
  return new RegExp(`^${re}$`);
}

function walk(root, dir = '') {
  const out = [];
  for (const entry of fs.readdirSync(path.join(root, dir), { withFileTypes: true })) {
    if (entry.name === 'node_modules' || entry.name.startsWith('.git')) continue;
    const rel = dir ? `${dir}/${entry.name}` : entry.name;
    if (entry.isDirectory()) out.push(...walk(root, rel));
    else if (entry.isFile()) out.push(rel);
  }
  return out;
}

/** Where a reference points: a file inside the site, another origin, or nothing to load. */
function resolveLocal(fromDir, url) {
  const u = url.trim();
  if (!u || u.startsWith('#')) return { skip: true };
  if (u.startsWith('//') || /^https?:/i.test(u)) return { external: u };
  if (/^[a-z][a-z0-9+.-]*:/i.test(u)) return { skip: true }; // data:, mailto:, tel:, blob:
  let p = u.split(/[?#]/)[0];
  if (!p) return { skip: true };
  try { p = decodeURIComponent(p); } catch { /* keep as written */ }
  const abs = p.startsWith('/') ? posix.normalize(p) : posix.normalize(posix.join('/', fromDir, p));
  return { path: abs };
}

function settle(page, opts) {
  const over = opts.overrides[page.page] || {};
  page.budget = over.budget ?? opts.budget;
  page.maxRequests = over.maxRequests ?? opts.maxRequests;
  page.bytes = page.files.reduce((sum, f) => sum + f.bytes, 0);
  if (page.bytes > page.budget) {
    page.problems.push({ type: 'over-budget', detail: `${formatSize(page.bytes)} is ${formatSize(page.bytes - page.budget)} over the ${formatSize(page.budget)} budget` });
  }
  if (page.requests > page.maxRequests) {
    page.problems.push({ type: 'too-many-requests', detail: `${page.requests} requests, the limit is ${page.maxRequests}` });
  }
  page.pass = !page.problems.some((p) => !isWarning(p, opts.external));
  return page;
}

/** Weigh every HTML page under `dir`. */
export async function weighDir(dir, options = {}) {
  const opts = { ...DEFAULT_OPTIONS, ...options };
  const root = path.resolve(dir);
  if (!fs.existsSync(root) || !fs.statSync(root).isDirectory()) throw new Error(`not a folder: ${dir}`);
  const ignore = opts.ignore.map(globToRegExp);
  const pages = walk(root)
    .filter((f) => /\.html?$/i.test(f) && !ignore.some((re) => re.test(f)))
    .sort();
  if (!pages.length) throw new Error(`no HTML files found in ${dir} (point onebar at the built site, e.g. dist/ or _site/)`);

  const cache = new Map();
  const load = (abs) => {
    if (cache.has(abs)) return cache.get(abs);
    const full = path.join(root, abs);
    let entry = null;
    if (fs.existsSync(full) && fs.statSync(full).isFile()) {
      if (TEXT_EXT.has(extOf(abs))) {
        const buf = fs.readFileSync(full);
        entry = { buf, bytes: transferSize(buf, abs, opts.encoding) };
      } else {
        // Images, fonts and video are counted as they are: no need to read a 200 MB clip to weigh it.
        entry = { buf: Buffer.alloc(0), bytes: fs.statSync(full).size };
      }
    }
    cache.set(abs, entry);
    return entry;
  };

  const report = { pages: [], pass: true };
  for (const rel of pages) {
    const pagePath = `/${rel}`;
    const files = new Map();
    const deferred = new Map();
    const externals = new Set();
    const problems = [];
    const missing = new Set();
    const runtime = [];
    const listen = (js, where) => {
      const names = findRuntimeLoading(js);
      if (names.length) runtime.push({ names, where });
    };

    const visit = (ref, fromDir, via) => {
      const target = resolveLocal(fromDir, ref.url);
      if (target.skip) return;
      if (target.external) {
        if (!ref.lazy && !externals.has(target.external)) {
          externals.add(target.external);
          problems.push({ type: 'external', detail: `${target.external} (asked for by ${via}) goes to another server and cannot be weighed` });
        }
        return;
      }
      const entry = load(target.path);
      if (!entry) {
        if (!missing.has(target.path)) {
          missing.add(target.path);
          problems.push({ type: 'missing', detail: `${target.path} (asked for by ${via}) does not exist` });
        }
        return;
      }
      if (ref.lazy) {
        if (!deferred.has(target.path)) deferred.set(target.path, { path: target.path, bytes: entry.bytes, kind: ref.kind, via });
        return;
      }
      if (files.has(target.path)) return;
      files.set(target.path, { path: target.path, bytes: entry.bytes, kind: ref.kind, via });
      const here = posix.dirname(target.path);
      if (ref.kind === 'style') {
        for (const r of extractCssRefs(entry.buf.toString('utf8'))) visit({ ...r, lazy: false, module: false }, here, target.path);
      } else if (ref.kind === 'script') {
        const js = entry.buf.toString('utf8');
        listen(js, target.path);
        if (ref.module) for (const r of extractJsImports(js)) visit({ url: r.url, kind: 'script', module: true, lazy: r.lazy }, here, target.path);
      }
    };

    const doc = load(pagePath);
    files.set(pagePath, { path: pagePath, bytes: doc.bytes, kind: 'document', via: null });
    const { refs, base, inline } = parsePage(doc.buf.toString('utf8'));
    for (const js of inline) listen(js, 'the page itself');
    let baseDir = posix.dirname(pagePath);
    let externalBase = null;
    if (base) {
      const b = resolveLocal(baseDir, base);
      if (b.external) externalBase = b.external;
      else if (b.path) baseDir = base.split(/[?#]/)[0].endsWith('/') ? b.path : posix.dirname(b.path);
    }
    for (const ref of refs) {
      const rooted = /^(\/|[a-z][a-z0-9+.-]*:|#)/i.test(ref.url);
      if (externalBase && !rooted) visit({ ...ref, url: new URL(ref.url, externalBase.startsWith('//') ? `https:${externalBase}` : externalBase).href }, baseDir, pagePath);
      else visit(ref, baseDir, pagePath);
    }
    for (const key of files.keys()) deferred.delete(key);
    const asked = runtimeProblem(mergeRuntime(runtime));
    if (asked) problems.push(asked);

    const page = settle({
      page: pagePath,
      bytes: 0,
      requests: files.size + externals.size,
      files: [...files.values()],
      deferred: [...deferred.values()],
      problems,
    }, opts);
    report.pages.push(page);
    if (!page.pass) report.pass = false;
  }
  return report;
}

// ---------------------------------------------------------------- weighing a live URL

const MAX_BODY = 25_000_000;

/** GET a URL and report the bytes the server put on the wire, plus the decoded body. */
function fetchRaw(url, timeout, hops = 5) {
  return new Promise((resolve, reject) => {
    const lib = url.startsWith('https:') ? import('node:https') : import('node:http');
    lib.then(({ default: client }) => {
      const req = client.get(url, { headers: { 'accept-encoding': 'br, gzip', 'user-agent': `onebar/${VERSION} (page weight check)`, accept: '*/*' } }, (res) => {
        const status = res.statusCode || 0;
        if (status >= 300 && status < 400 && res.headers.location) {
          res.resume();
          if (hops <= 0) return reject(new Error('too many redirects'));
          return fetchRaw(new URL(res.headers.location, url).href, timeout, hops - 1).then(resolve, reject);
        }
        if (status >= 400) { res.resume(); return reject(new Error(`HTTP ${status}`)); }
        const chunks = [];
        let wire = 0;
        res.on('data', (c) => {
          wire += c.length;
          if (wire > MAX_BODY) { req.destroy(new Error('larger than 25 MB, stopped')); return; }
          chunks.push(c);
        });
        res.on('error', reject);
        res.on('end', () => {
          const raw = Buffer.concat(chunks);
          const enc = String(res.headers['content-encoding'] || '').toLowerCase();
          let body = raw;
          try {
            if (enc.includes('br')) body = zlib.brotliDecompressSync(raw);
            else if (enc.includes('gzip')) body = zlib.gunzipSync(raw);
            else if (enc.includes('deflate')) body = zlib.inflateSync(raw);
          } catch { /* weigh it anyway; parsing just finds nothing */ }
          resolve({ url, wire, body, type: String(res.headers['content-type'] || '') });
        });
      });
      req.setTimeout(timeout, () => req.destroy(new Error(`timed out after ${timeout} ms`)));
      req.on('error', reject);
    }, reject);
  });
}

/** Weigh one live page: fetch it and everything it asks for at first load. */
export async function weighUrl(pageUrl, options = {}) {
  const opts = { ...DEFAULT_OPTIONS, ...options };
  const timeout = opts.timeout ?? 15_000;
  let doc;
  try {
    doc = await fetchRaw(pageUrl, timeout);
  } catch (err) {
    throw new Error(`could not load ${pageUrl}: ${err.message}`);
  }
  const origin = new URL(doc.url);
  const files = new Map();
  const deferred = new Map();
  const problems = [];
  const claimed = new Set([doc.url]);
  const runtime = [];
  const listen = (js, where) => {
    const names = findRuntimeLoading(js);
    if (names.length) runtime.push({ names, where });
  };
  files.set(doc.url, { path: doc.url, bytes: doc.wire, kind: 'document', via: null, thirdParty: false });

  let active = 0;
  const waiting = [];
  const slot = async () => {
    if (active >= 8) await new Promise((r) => waiting.push(r));
    active++;
  };
  const release = () => { active--; const next = waiting.shift(); if (next) next(); };

  const visit = async (ref, baseUrl, via) => {
    let target;
    try { target = new URL(ref.url, baseUrl); } catch { return; }
    if (target.protocol !== 'http:' && target.protocol !== 'https:') return;
    target.hash = '';
    const key = target.href;
    if (ref.lazy) {
      if (!deferred.has(key)) deferred.set(key, { path: key, bytes: null, kind: ref.kind, via });
      return;
    }
    if (claimed.has(key)) return;
    claimed.add(key);
    await slot();
    let got;
    try {
      got = await fetchRaw(key, timeout);
    } catch (err) {
      problems.push({ type: 'missing', detail: `${key} (asked for by ${via}): ${err.message}` });
      return;
    } finally {
      release();
    }
    files.set(key, { path: got.url, bytes: got.wire, kind: ref.kind, via, thirdParty: new URL(got.url).host !== origin.host });
    const text = () => got.body.toString('utf8');
    if (ref.kind === 'style') {
      await Promise.all(extractCssRefs(text()).map((r) => visit({ ...r, lazy: false, module: false }, got.url, key)));
    } else if (ref.kind === 'script') {
      listen(text(), got.url);
      if (ref.module) await Promise.all(extractJsImports(text()).map((r) => visit({ url: r.url, kind: 'script', module: true, lazy: r.lazy }, got.url, key)));
    }
  };

  const { refs, base, inline } = parsePage(doc.body.toString('utf8'));
  for (const js of inline) listen(js, 'the page itself');
  let baseUrl = doc.url;
  if (base) { try { baseUrl = new URL(base, doc.url).href; } catch { /* ignore a broken <base> */ } }
  await Promise.all(refs.map((ref) => visit(ref, baseUrl, doc.url)));
  for (const key of files.keys()) deferred.delete(key);
  const asked = runtimeProblem(mergeRuntime(runtime));
  if (asked) problems.push(asked);

  const page = settle({
    page: pageUrl,
    bytes: 0,
    requests: files.size,
    files: [...files.values()],
    deferred: [...deferred.values()],
    problems,
  }, opts);
  return { pages: [page], pass: page.pass };
}

// ---------------------------------------------------------------- scorecard

export const VERSION = '0.1.0';

export function renderScorecard(report, { verbose = false, color = false, options = DEFAULT_OPTIONS } = {}) {
  const paint = (code, s) => (color ? `\x1b[${code}m${s}\x1b[0m` : s);
  const green = (s) => paint('32', s);
  const red = (s) => paint('31', s);
  const dim = (s) => paint('2', s);
  const bold = (s) => paint('1', s);
  const lines = [];
  lines.push(`${bold('onebar')} ${dim(`· budget ${formatSize(options.budget)} per page · ${options.maxRequests} requests · text as ${options.encoding}`)}`);
  lines.push('');
  const width = Math.min(48, Math.max(...report.pages.map((p) => p.page.length)));
  const CELLS = 20;
  for (const p of report.pages) {
    const ratio = p.bytes / p.budget;
    const filled = Math.min(CELLS, Math.round(ratio * CELLS));
    // Plain characters only: block glyphs come out uneven in many fonts and on the web.
    const bar = `[${'#'.repeat(filled)}${'.'.repeat(CELLS - filled)}${ratio > 1 ? '>' : ']'}`;
    const verdict = p.pass ? green('PASS') : red('OVER');
    const name = p.page.length > width ? `…${p.page.slice(-(width - 1))}` : p.page.padEnd(width);
    lines.push(`  ${verdict}  ${name}  ${formatSize(p.bytes).padStart(9)}  ${p.pass ? green(bar) : red(bar)} ${String(p.requests).padStart(3)} req`);
    const showFiles = verbose || p.problems.some((x) => x.type === 'over-budget' || x.type === 'too-many-requests');
    if (showFiles) {
      const sorted = [...p.files].sort((a, b) => b.bytes - a.bytes);
      const shown = verbose ? sorted : sorted.slice(0, 5);
      for (const f of shown) lines.push(dim(`          ${formatSize(f.bytes).padStart(9)}  ${f.path}${f.thirdParty ? '  (third party)' : ''}`));
      if (shown.length < sorted.length) lines.push(dim(`          … and ${sorted.length - shown.length} smaller files (--verbose lists them)`));
    }
    for (const x of p.problems) {
      const serious = !isWarning(x, options.external);
      lines.push(`        ${serious ? red('x') : dim('!')} ${x.detail}`);
    }
    if (verbose && p.deferred.length) {
      for (const d of p.deferred) lines.push(dim(`          deferred, not counted: ${d.path}${d.bytes == null ? '' : ` (${formatSize(d.bytes)})`}`));
    }
  }
  lines.push('');
  const total = report.pages.length;
  const failed = report.pages.filter((p) => !p.pass).length;
  const noun = total === 1 ? 'page' : 'pages';
  lines.push(failed ? red(`${failed} of ${total} ${noun} over budget`) : green(`${total} ${noun}, all under budget`));
  return lines.join('\n');
}

// ---------------------------------------------------------------- command line

const USAGE = `usage: onebar <folder | url> [options]

Weighs every page of a built site the way a phone on a weak connection
loads it. Exits 1 when any page is over budget.

  <folder>              the built site (dist/, _site/, public/ ...)
  <url>                 or one live page, weighed by what the server sends

  --budget <size>       weight allowed per page            (default 100kb)
  --requests <n>        requests allowed per page          (default 10)
  --encoding <how>      how text is served: gzip, br, none (default gzip)
  --external <policy>   requests to other servers: fail, warn (default fail)
  --ignore <glob>       skip pages, e.g. "drafts/**" (repeatable)
  --verbose             list every file of every page
  --json                print the report as JSON
  --no-color            plain output
  -h, --help            this text
  -v, --version         version

Settings can also live in onebar.json next to the site or in the current
folder: { "budget": "100kb", "requests": 10, "ignore": [], "pages": {
"/gallery.html": { "budget": "250kb" } } }. Flags win over the file.`;

class UsageError extends Error {}

const CONFIG_KEYS = ['budget', 'requests', 'encoding', 'external', 'ignore', 'pages'];
const PAGE_KEYS = ['budget', 'requests'];

function readConfig(dirs) {
  for (const dir of dirs) {
    const file = path.join(dir, 'onebar.json');
    if (!fs.existsSync(file)) continue;
    // It is there, so someone set limits in it. Weighing with the defaults instead would
    // pass or fail pages against limits nobody chose.
    let text;
    try { text = fs.readFileSync(file, 'utf8'); } catch (err) {
      throw new UsageError(`${file}: onebar.json could not be read: ${err.message}`);
    }
    let raw;
    try { raw = JSON.parse(text); } catch (err) {
      throw new UsageError(`${file} is not valid JSON: ${err.message}`);
    }
    if (raw === null || typeof raw !== 'object' || Array.isArray(raw)) throw new UsageError(`${file} has to hold one JSON object of settings`);
    for (const key of Object.keys(raw)) {
      if (!CONFIG_KEYS.includes(key)) throw new UsageError(`${file}: unknown setting "${key}" (the settings are ${CONFIG_KEYS.join(', ')})`);
    }
    for (const [name, v] of Object.entries(raw.pages && typeof raw.pages === 'object' ? raw.pages : {})) {
      for (const key of Object.keys(v && typeof v === 'object' ? v : {})) {
        if (!PAGE_KEYS.includes(key)) throw new UsageError(`${file}: unknown setting "${key}" for page ${name} (a page can set ${PAGE_KEYS.join(', ')})`);
      }
    }
    const out = {};
    if (raw.budget != null) out.budget = parseSize(raw.budget);
    if (raw.requests != null) out.maxRequests = Number(raw.requests);
    if (raw.encoding != null) out.encoding = raw.encoding;
    if (raw.external != null) out.external = raw.external;
    if (Array.isArray(raw.ignore)) out.ignore = raw.ignore;
    if (raw.pages && typeof raw.pages === 'object') {
      out.overrides = {};
      for (const [page, v] of Object.entries(raw.pages)) {
        out.overrides[page.startsWith('/') || /^https?:/.test(page) ? page : `/${page}`] = {
          ...(v.budget != null ? { budget: parseSize(v.budget) } : {}),
          ...(v.requests != null ? { maxRequests: Number(v.requests) } : {}),
        };
      }
    }
    return out;
  }
  return {};
}

function parseArgs(argv) {
  const flags = { ignore: [] };
  let target = null;
  const args = [];
  for (const a of argv) {
    const eq = /^(--[a-z-]+)=(.*)$/.exec(a);
    if (eq) args.push(eq[1], eq[2]); else args.push(a);
  }
  for (let i = 0; i < args.length; i++) {
    const a = args[i];
    const value = () => {
      if (i + 1 >= args.length) throw new UsageError(`${a} needs a value`);
      return args[++i];
    };
    if (a === '-h' || a === '--help') flags.help = true;
    else if (a === '-v' || a === '--version') flags.version = true;
    else if (a === '--json') flags.json = true;
    else if (a === '--verbose') flags.verbose = true;
    else if (a === '--no-color') flags.noColor = true;
    else if (a === '--budget') flags.budget = parseSize(value());
    else if (a === '--requests') {
      const n = Number(value());
      if (!Number.isInteger(n) || n < 0) throw new UsageError('--requests needs a whole number');
      flags.maxRequests = n;
    } else if (a === '--encoding') {
      flags.encoding = value();
    } else if (a === '--external') {
      flags.external = value();
    } else if (a === '--ignore') flags.ignore.push(value());
    else if (a.startsWith('-')) throw new UsageError(`unknown option ${a}`);
    else if (target === null) target = a;
    else throw new UsageError(`one folder or URL at a time (got "${target}" and "${a}")`);
  }
  return { flags, target };
}

export async function main(argv = process.argv.slice(2)) {
  let parsed;
  try {
    parsed = parseArgs(argv);
    const { flags, target } = parsed;
    if (flags.help) { console.log(USAGE); return 0; }
    if (flags.version) { console.log(VERSION); return 0; }
    if (!target) throw new UsageError('nothing to weigh');
    const isUrl = /^https?:\/\//i.test(target);
    const config = readConfig(isUrl ? [process.cwd()] : [path.resolve(target), process.cwd()]);
    const { ignore, help, version, json, verbose, noColor, ...direct } = flags;
    const options = { ...DEFAULT_OPTIONS, ...config, ...direct };
    options.ignore = [...(config.ignore || []), ...ignore];
    if (!['gzip', 'br', 'none'].includes(options.encoding)) throw new UsageError(`encoding must be gzip, br or none (got "${options.encoding}")`);
    if (!['fail', 'warn'].includes(options.external)) throw new UsageError(`external must be fail or warn (got "${options.external}")`);
    if (!Number.isFinite(options.maxRequests)) throw new UsageError('requests must be a number');
    const report = isUrl ? await weighUrl(target, options) : await weighDir(target, options);
    if (json) {
      const { budget, maxRequests, encoding, external } = options;
      console.log(JSON.stringify({ tool: 'onebar', version: VERSION, options: { budget, maxRequests, encoding, external }, ...report }, null, 2));
    } else {
      const color = !noColor && !process.env.NO_COLOR && Boolean(process.stdout.isTTY);
      console.log(renderScorecard(report, { verbose, color, options }));
    }
    return report.pass ? 0 : 1;
  } catch (err) {
    console.error(`onebar: ${err.message}`);
    if (err instanceof UsageError) console.error('\n' + USAGE.split('\n')[0] + '   (--help for all options)');
    return 2;
  }
}

const invoked = process.argv[1] && (() => {
  try { return fs.realpathSync(process.argv[1]) === fs.realpathSync(fileURLToPath(import.meta.url)); } catch { return false; }
})();
if (invoked) main().then((code) => { process.exitCode = code; });
