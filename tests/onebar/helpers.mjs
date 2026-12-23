import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import zlib from 'node:zlib';
import { fileURLToPath } from 'node:url';

export const SCALE = fileURLToPath(new URL('../../skills/onebar/scripts/weigh.mjs', import.meta.url));
export const REPO = fileURLToPath(new URL('../../', import.meta.url));

/** Write a tree of files ({ 'a/b.css': 'text' | Buffer }) into a fresh temp dir. */
export function site(files) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'onebar-'));
  for (const [rel, body] of Object.entries(files)) {
    const full = path.join(dir, rel);
    fs.mkdirSync(path.dirname(full), { recursive: true });
    fs.writeFileSync(full, body);
  }
  return dir;
}

export const gz = (body) => {
  const buf = Buffer.isBuffer(body) ? body : Buffer.from(body);
  return Math.min(buf.length, zlib.gzipSync(buf, { level: 9 }).length);
};

/** Deterministic incompressible bytes, so "binary" fixtures have a stable weight. */
export function noise(n, seed = 1) {
  const out = Buffer.alloc(n);
  let x = seed >>> 0 || 1;
  for (let i = 0; i < n; i++) {
    x ^= x << 13; x >>>= 0; x ^= x >>> 17; x ^= x << 5; x >>>= 0;
    out[i] = x & 0xff;
  }
  return out;
}

export const DEFAULTS = {
  budget: 100_000,
  maxRequests: 10,
  encoding: 'gzip',
  external: 'fail',
  ignore: [],
  overrides: {},
};

export const page = (report, name) => report.pages.find((p) => p.page === name);
export const fileOf = (p, name) => p.files.find((f) => f.path === name);
