// Adds up what browser.py saw each page fetch, with the scale's own arithmetic: text
// as gzip, everything else as it is on disk.
//
//   node sizes.mjs <site built with the skill> <site built without it>
import fs from 'node:fs';
import path from 'node:path';
import { transferSize } from '../../skills/onebar/scripts/weigh.mjs';

const dirs = { with: process.argv[2], without: process.argv[3] };
const reqs = JSON.parse(fs.readFileSync('requests.json', 'utf8'));
const size = (site, url) => {
  let f = path.join(dirs[site], decodeURIComponent(url));
  if (url.endsWith('/')) f = path.join(f, 'index.html');
  return transferSize(fs.readFileSync(f), f, 'gzip');
};
const rows = [];
for (const [key, r] of Object.entries(reqs)) {
  const [site, screen, page] = key.split('|');
  const sum = (list) => list.reduce((a, u) => a + size(site, u), 0);
  rows.push({ site, screen, page, onOpenBytes: sum(r.opened), onOpenRequests: r.opened.length, scrolledBytes: sum(r.scrolled), scrolledRequests: r.scrolled.length, otherHosts: r.outside.length });
}
console.table(rows);
fs.writeFileSync('browser.json', `${JSON.stringify(rows, null, 1)}\n`);
