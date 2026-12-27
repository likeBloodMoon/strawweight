#!/usr/bin/env node
// Draws a scorecard as an SVG card, from the JSON either scale prints with --json.
// The README uses these so a scorecard looks the same on every screen.
//
//   node scripts/scorecard-svg.mjs <scorecard.json> <out.svg> ["Caption shown above the card"]
import fs from 'node:fs';
import { barsText, limitsText, rangeOf } from '../skills/onebar/scripts/weigh.mjs';

const [, , input, output, caption = ''] = process.argv;
if (!input || !output) {
  console.error('usage: node scripts/scorecard-svg.mjs <scorecard.json> <out.svg> ["caption"]');
  process.exit(2);
}
const data = JSON.parse(fs.readFileSync(input, 'utf8'));

const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
const kb = (b) => (b < 1000 ? `${b} B` : b < 1e6 ? `${(b / 1e3).toFixed(1)} kB` : `${(b / 1e6).toFixed(2)} MB`);
const mib = (b) => {
  if (b < 1024) return `${b} B`;
  if (b < 1048576) return `${Math.round(b / 1024)} KB`;
  const mb = b / 1048576;
  return mb < 100 ? `${mb.toFixed(2)} MB` : `${Math.round(mb)} MB`;
};

/** Break a sentence into lines no longer than `width`, so nothing runs off the card. */
function wrap(text, width) {
  const out = [];
  for (const word of String(text).split(/\s+/)) {
    const last = out[out.length - 1];
    if (last !== undefined && `${last} ${word}`.length <= width) out[out.length - 1] = `${last} ${word}`;
    else out.push(word);
  }
  return out;
}

// Each line is one of: { row }, { note, tone }, { gap }.
const lines = [];
let title;
let verdict;
let pass;

if (data.tool === 'onebar') {
  const o = data.options;
  title = `onebar · ${limitsText(o)} · ${data.mode === 'browser' ? 'opened in a browser' : `text as ${o.encoding}`}`;
  for (const p of data.pages) {
    lines.push({ row: { ok: p.pass, label: p.page, value: kb(p.bytes), ratio: p.bytes / p.budget, tail: `${p.requests} req` } });
    if (!p.pass) {
      const heavy = [...p.files].sort((a, b) => b.bytes - a.bytes).slice(0, 4);
      for (const f of heavy) lines.push({ lead: kb(f.bytes), note: f.path, tone: 'dim' });
    }
    // A warning is told on a passing page too; it never counts against the page.
    for (const x of p.problems) {
      const warning = x.type === 'runtime' || (x.type === 'external' && o.external !== 'fail');
      if (p.pass && !warning) continue;
      const [first, ...rest] = wrap(x.detail, 82);
      lines.push({ note: `${warning ? '!' : 'x'} ${first}`, tone: warning ? 'dim' : 'bad' });
      for (const more of rest) lines.push({ note: `  ${more}`, tone: warning ? 'dim' : 'bad' });
    }
    if (p.fits) lines.push({ note: `fits: ${barsText(p.fits)} (${kb(rangeOf(p.fits).budget)}, ${rangeOf(p.fits).maxRequests} requests), if whoever owns the limit wants that`, tone: 'dim' });
  }
  const failed = data.pages.filter((p) => !p.pass).length;
  const noun = data.pages.length === 1 ? 'page' : 'pages';
  pass = failed === 0;
  verdict = pass ? `${data.pages.length} ${noun}, all under budget` : `${failed} of ${data.pages.length} ${noun} over budget`;
} else if (data.tool === 'onemeg') {
  const b = data.budget;
  const m = data.measured;
  title = `onemeg · ${b.class} class${b.from === 'default' ? ' (default, nobody chose)' : ''}${b.own.length ? `, own limit for ${b.own.join(', ')}` : ''}`;
  const ratios = {
    file: m.fileBytes / b.maxFile,
    memory: m.privateBytes / b.maxMemory,
    peak: b.maxPeak ? m.peakPrivateBytes / b.maxPeak : 0,
    kept: b.maxKept ? m.keptBytes / b.maxKept : 0,
    'idle CPU': b.maxCpu > 0 ? Number(m.idleCpuPercent) / b.maxCpu : 0,
    freeze: b.maxFreeze ? m.freezeMs / b.maxFreeze : 0,
    startup: b.maxStartup ? m.startupMs / b.maxStartup : 0,
  };
  for (const v of data.verdicts) {
    lines.push({ row: { ok: v.pass, label: v.metric, value: v.value, ratio: ratios[v.metric] ?? 0, tail: `of ${v.limit}` } });
  }
  const facts = [];
  if (m.processes) facts.push(`${m.processes} ${m.processes === 1 ? 'process' : 'processes'}`);
  if (m.residentBytes != null) facts.push(`${mib(m.residentBytes)} in RAM counting shared libraries`);
  if (m.afterTaskBytes != null) facts.push(`${mib(m.afterTaskBytes)} after the task`);
  if (m.committedBytes != null) facts.push(`committed ${mib(m.committedBytes)}`);
  if (m.privateBytes != null && m.keptBytes == null) facts.unshift('weighed at rest only, no task was given');
  // The startup row shows a warm start. When the scale had to start the app again, the
  // first start goes on the card too, so the row is not read as the whole story.
  const again = (data.notes || []).map((n) => /the first start took (\d+) ms/.exec(n)).find(Boolean);
  if (again) facts.push(`first start ${again[1]} ms`);
  for (const k of data.notChecked || []) {
    if (k.metric === 'kept' && m.keptBytes == null && m.privateBytes != null) continue; // said above
    facts.push(`${k.metric} not checked`);
  }
  // Wrap the facts so the line never runs off the card.
  const wrapped = [];
  for (const f of facts) {
    const last = wrapped[wrapped.length - 1];
    if (last && `${last} · ${f}`.length <= 76) wrapped[wrapped.length - 1] = `${last} · ${f}`;
    else wrapped.push(f);
  }
  if (wrapped.length) lines.push({ gap: true });
  for (const w of wrapped) lines.push({ note: w, tone: 'dim' });
  const over = data.verdicts.filter((v) => !v.pass).map((v) => v.metric);
  pass = over.length === 0;
  if (!pass && data.fits) lines.push({ note: `fits: ${data.fits} class, if whoever owns the limit wants that`, tone: 'dim' });
  verdict = pass ? 'under budget' : `over budget: ${over.join(', ')}`;
} else {
  console.error('not a onebar or onemeg scorecard');
  process.exit(2);
}

// Layout. Columns are placed by position, so nothing depends on glyph widths.
const W = 820;
const PAD = 28;
const X = { pill: PAD, label: PAD + 64, value: 372, bar: 392, barW: 230, tail: 640 };
const ROW = 30;
const NOTE = 22;
let y = PAD + (caption ? 26 : 0);
const body = [];
const push = (s) => body.push(s);
const t = (x, yy, s, cls, anchor) => push(`<text x="${x}" y="${yy}" class="${cls}"${anchor ? ` text-anchor="${anchor}"` : ''}>${esc(s)}</text>`);

if (caption) t(PAD, PAD + 4, caption, 'cap');
y += 6;
t(PAD, y, title, 'dim');
y += 22;
for (const line of lines) {
  if (line.gap) { y += 8; continue; }
  if (line.note) {
    y += NOTE;
    if (line.lead) {
      t(X.label + 76, y - 6, line.lead, line.tone, 'end');
      t(X.label + 90, y - 6, line.note, line.tone);
    } else t(X.label, y - 6, line.note, line.tone);
    continue;
  }
  const r = line.row;
  y += ROW;
  const mid = y - 10;
  push(`<rect x="${X.pill}" y="${mid - 11}" width="52" height="22" rx="5" class="${r.ok ? 'okbg' : 'badbg'}"/>`);
  t(X.pill + 26, mid + 5, r.ok ? 'PASS' : 'OVER', r.ok ? 'ok pill' : 'bad pill', 'middle');
  t(X.label, mid + 5, r.label, 'txt');
  t(X.value, mid + 5, r.value, 'txt b', 'end');
  const fill = Math.max(r.ratio > 0 ? 3 : 0, Math.min(1, r.ratio) * X.barW);
  push(`<rect x="${X.bar}" y="${mid - 6}" width="${X.barW}" height="12" rx="6" class="track"/>`);
  if (fill > 0) push(`<rect x="${X.bar}" y="${mid - 6}" width="${fill.toFixed(1)}" height="12" rx="6" class="${r.ok ? 'okfill' : 'badfill'}"/>`);
  if (r.ratio > 1) push(`<path d="M${X.bar + X.barW + 4} ${mid - 7}l9 7-9 7z" class="badfill"/>`);
  t(X.tail, mid + 5, r.tail, 'dim');
}
y += 34;
t(PAD, y - 8, verdict, pass ? 'ok b' : 'bad b');
const H = y + PAD - 12;

const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}" role="img" aria-label="${esc(`${caption ? `${caption}. ` : ''}${verdict}`)}">
<style>
text{font-family:ui-monospace,SFMono-Regular,"SF Mono",Menlo,Consolas,"Liberation Mono",monospace;font-size:14px}
.cap{font-family:system-ui,-apple-system,"Segoe UI",Roboto,sans-serif;font-size:14px;font-weight:600;fill:#e6edf3}
.txt{fill:#e6edf3}.dim{fill:#8b949e}.b{font-weight:700}.pill{font-size:12px;font-weight:700}
.ok{fill:#3fb950}.bad{fill:#ff7b72}.okbg{fill:#12261e}.badbg{fill:#3c1618}
.track{fill:#21262d}.okfill{fill:#3fb950}.badfill{fill:#f85149}
</style>
<rect width="${W}" height="${H}" rx="12" fill="#0d1117"/>
<rect x=".5" y=".5" width="${W - 1}" height="${H - 1}" rx="11.5" fill="none" stroke="#30363d"/>
${body.join('\n')}
</svg>
`;
fs.writeFileSync(output, svg);
console.log(`${output}: ${verdict}`);
