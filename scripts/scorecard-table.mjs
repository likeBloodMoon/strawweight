#!/usr/bin/env node
// Turns onemeg --json scorecards into one Markdown table.
// usage: node scorecard-table.mjs "Label=path.json" "Other label=other.json" ...
import fs from 'node:fs';

const size = (bytes) => {
  if (bytes == null) return 'not measured';
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  const mb = bytes / (1024 * 1024);
  return mb < 100 ? `${mb.toFixed(2)} MB` : `${Math.round(mb)} MB`;
};

const rows = [];
for (const arg of process.argv.slice(2)) {
  const at = arg.lastIndexOf('=');
  const label = arg.slice(0, at);
  const file = arg.slice(at + 1);
  let m = null;
  try { m = JSON.parse(fs.readFileSync(file, 'utf8')).measured; } catch { /* not weighed in this run */ }
  rows.push(m
    ? `| ${label} | ${size(m.fileBytes)} | ${size(m.privateBytes)} | ${m.processes} | ${m.idleCpuPercent == null ? 'not measured' : `${Number(m.idleCpuPercent).toFixed(1)} %`} |`
    : `| ${label} | not measured in this run | | | |`);
}
console.log('| Program | Shipped size | Idle memory | Processes | Idle CPU |');
console.log('|---|---|---|---|---|');
console.log(rows.join('\n'));
