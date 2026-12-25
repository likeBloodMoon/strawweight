#!/usr/bin/env node
// Writes a log file of a given size for weighing viewers with: ordinary-looking lines
// of varying length, the same on every run.
//
//   node scripts/make-big-log.mjs <file> <megabytes>
import fs from 'node:fs';

const [file, megabytes] = process.argv.slice(2);
if (!file || !(Number(megabytes) > 0)) {
  console.error('usage: node scripts/make-big-log.mjs <file> <megabytes>');
  process.exit(2);
}
const target = Math.round(Number(megabytes) * 1024 * 1024);

const levels = ['INFO ', 'INFO ', 'INFO ', 'DEBUG', 'WARN ', 'ERROR'];
const parts = ['http', 'db', 'cache', 'auth', 'queue', 'worker', 'scheduler'];
const messages = [
  'request handled in {n} ms',
  'connection {n} returned to the pool',
  'cache miss for key user:{n}:profile, loading from the database',
  'retrying job {n} after a timeout; this is attempt 2 of 5 and the previous one took far longer than expected',
  'session {n} expired',
  'wrote {n} rows',
];

let seed = 20261226;
const random = (below) => {
  seed = (seed * 1103515245 + 12345) & 0x7fffffff;
  return (seed >> 8) % below;
};

const out = fs.openSync(file, 'w');
let written = 0;
let line = 0;
let clock = Date.UTC(2026, 0, 1);
while (written < target) {
  // About a megabyte at a time.
  const block = [];
  let size = 0;
  while (size < 1024 * 1024 && written + size < target) {
    line += 1;
    clock += random(40);
    const text = `${new Date(clock).toISOString()} ${levels[random(levels.length)]} [${parts[random(parts.length)]}] ${messages[random(messages.length)].replace('{n}', String(random(100000)))} (line ${line})\r\n`;
    block.push(text);
    size += text.length;
  }
  const bytes = Buffer.from(block.join(''), 'latin1');
  fs.writeSync(out, bytes);
  written += bytes.length;
}
fs.closeSync(out);
console.log(`${file}: ${(written / 1024 / 1024).toFixed(1)} MB, ${line.toLocaleString('en-US')} lines`);
