#!/usr/bin/env node
// Rebuilds everything in the README that comes from a CI run: the scorecard cards,
// the memory chart, the comparison table (also the table in the toolkit guide) and
// the old-guard tables (also in the weight-class guide).
//
//   node scripts/update-readme.mjs <folder with the run's *-scorecard.json> <url of the run>
//
// Download the folder with:  gh run download <run id> --name windows-scorecards
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { readClasses, whole } from './limits.mjs';

const [, , dir, runUrl] = process.argv;
if (!dir || !runUrl) {
  console.error('usage: node scripts/update-readme.mjs <folder with *-scorecard.json> <run url>');
  process.exit(2);
}
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const read = (name) => JSON.parse(fs.readFileSync(path.join(dir, `${name}-scorecard.json`), 'utf8'));

const programs = [
  { key: 'jot', name: 'Jot (native controls)', chart: 'Jot (native controls)', strong: true },
  { key: 'notepad', name: 'Notepad, as shipped on that machine', chart: 'Notepad' },
  { key: 'winforms', name: 'Empty Windows Forms window (.NET, runtime not counted)', chart: 'Empty Windows Forms window' },
  { key: 'paint', name: 'Paint, as shipped on that machine', chart: 'Paint' },
  { key: 'electron', name: 'Empty Electron window', chart: 'Empty Electron window' },
  { key: 'webview2', name: 'Empty window hosting the system web view (WebView2)', chart: 'Empty WebView2 window' },
].map((p) => ({ ...p, m: read(p.key).measured })).sort((a, b) => a.m.privateBytes - b.m.privateBytes);

const size = (b) => {
  if (b < 1048576) return `${Math.round(b / 1024)} KB`;
  const mb = b / 1048576;
  return mb < 100 ? `${mb.toFixed(2)} MB` : `${Math.round(mb)} MB`;
};
const mb = (b) => (b / 1048576).toFixed(2);
const by = Object.fromEntries(programs.map((p) => [p.key, p.m]));
const round = (n) => (n >= 1000 ? `${Math.round(n / 100) * 100}`.replace(/\B(?=(\d{3})+(?!\d))/g, ',') : `${Math.round(n)}`);

// ---- comparison table and the sentences that quote it
const table = [
  '| Program | Shipped size | Idle memory | Processes |',
  '|---|---|---|---|',
  ...programs.map((p) => {
    const b = (s) => (p.strong ? `**${s}**` : s);
    return `| ${b(p.name)} | ${b(size(p.m.fileBytes))} | ${b(size(p.m.privateBytes))} | ${p.m.processes} |`;
  }),
].join('\n');
const memTimes = round(by.electron.privateBytes / by.jot.privateBytes);
const fileTimes = round(by.electron.fileBytes / by.jot.fileBytes);
const facts = `An empty Electron window uses about ${memTimes} times the memory of Jot and ships at
about ${fileTimes} times the size. The web view shell is ${size(by.webview2.fileBytes)} on disk and
${size(by.webview2.privateBytes)} in memory across ${by.webview2.processes} processes, because those processes are a
browser. onemeg counts every process an app starts, so that can't hide.`;

const fill = (file, marker, content) => {
  const full = path.join(root, file);
  const text = fs.readFileSync(full, 'utf8');
  const re = new RegExp(`(<!-- ${marker}:start -->)[\\s\\S]*?(<!-- ${marker}:end -->)`);
  if (!re.test(text)) throw new Error(`${file} has no ${marker} markers`);
  fs.writeFileSync(full, text.replace(re, `$1\n${content}\n$2`));
};
fill('README.md', 'comparison', `${table}\n\n${facts}\n\nMeasured in [this CI run](${runUrl}) on GitHub's \`windows-latest\` machine.`);
fill('README.md', 'headline', `Jot, the example app in this repo, idles at **${size(by.jot.privateBytes)}**. An empty Electron window idles at **${size(by.electron.privateBytes)}**.`);
fill('skills/onemeg/references/toolkits.md', 'comparison', `${table}\n\nFrom [one CI run](${runUrl}) on GitHub's \`windows-latest\` machine.`);

// ---- the old guard: the readings the weight classes are set from
const maybe = (name) => {
  try { return JSON.parse(fs.readFileSync(path.join(dir, `${name}-scorecard.json`), 'utf8')).measured; } catch { return null; }
};
const cell = (v, f = size) => (v == null ? '' : f(v));
const ms = (v) => `${v} ms`;
const limits = Object.fromEntries(readClasses().map((c) => [c.name, {
  file: whole(c.max_file), rest: whole(c.max_memory), peak: whole(c.max_peak), kept: whole(c.max_kept), startup: `${c.max_startup_ms} ms`,
}]));
const guard = [
  { key: 'notepad', cls: 'utility', name: 'Notepad, as shipped on that machine' },
  { key: '7zip', cls: 'document', name: '7-Zip File Manager', doc: 'a folder of 5,000 files' },
  { key: 'notepadpp', cls: 'document', name: 'Notepad++', doc: 'a 5 MB text file' },
  { key: 'sumatrapdf', cls: 'document', name: 'SumatraPDF', doc: 'a 300-page PDF' },
  { key: 'paint', cls: 'media', name: 'Paint, as shipped on that machine', doc: 'a 12-megapixel picture' },
  { key: 'jpegview', cls: 'media', name: 'JPEGView', doc: 'a 12-megapixel picture' },
  { key: 'mpchc', cls: 'media', name: 'MPC-HC', doc: '' },
  { key: 'sublime', cls: 'studio', name: 'Sublime Text', doc: 'a 5 MB text file' },
  { key: 'krita', cls: 'studio', name: 'Krita', doc: 'a 12-megapixel picture' },
  { key: 'inkscape', cls: 'studio', name: 'Inkscape', doc: 'a drawing of 5,000 curves' },
].map((g) => ({ ...g, rest: maybe(`guard-${g.key}-rest`), work: maybe(`guard-${g.key}-work`), task: maybe(`guard-${g.key}-task`) }));

const guardRows = ['| Program | Ships at | At rest | Holding the document | Peak | Startup | The document |', '|---|---|---|---|---|---|---|'];
for (const cls of Object.keys(limits)) {
  for (const g of guard.filter((x) => x.cls === cls)) {
    const any = g.rest ?? g.work ?? g.task;
    if (!any) {
      guardRows.push(`| ${g.name} | not weighed in this run | | | | | |`);
      continue;
    }
    const peaks = [g.rest, g.work, g.task].filter(Boolean).map((m) => m.peakPrivateBytes).filter((v) => v != null);
    const starts = [g.rest, g.work, g.task].filter(Boolean).map((m) => m.startupMs).filter((v) => v != null);
    guardRows.push(`| ${g.name} | ${cell(any.fileBytes)} | ${cell(g.rest?.privateBytes)} | ${cell(g.work?.privateBytes)} | ${cell(peaks.length ? Math.max(...peaks) : null)} | ${cell(starts.length ? Math.max(...starts) : null, ms)} | ${g.work ? g.doc : ''} |`);
  }
  const l = limits[cls];
  guardRows.push(`| **${cls} class limit** | **${l.file}** | **${l.rest}** | | **${l.peak}** | **${l.startup}** | |`);
}

const jotTask = maybe('jot');
const taskRows = ['| Program | The task | At rest | Peak | Kept | Longest freeze |', '|---|---|---|---|---|---|'];
const taskRow = (name, what, m) => {
  if (m && m.keptBytes != null) taskRows.push(`| ${name} | ${what} | ${size(m.privateBytes)} | ${size(m.peakPrivateBytes)} | ${size(m.keptBytes)} | ${cell(m.freezeMs, ms)} |`);
};
taskRow('Notepad', 'a 100 KB note pasted in, then deleted', guard.find((g) => g.key === 'notepad').task);
taskRow('**Jot**, this repo\'s example app', 'the same note, also saved to disk', jotTask);
const taskLimit = (cls) => taskRows.push(`| **${cls} class limit** | | **${limits[cls].rest}** | **${limits[cls].peak}** | **${limits[cls].kept}** | **100 ms** |`);
taskLimit('utility');
taskRow('Notepad++', 'a 5 MB text file opened, then closed', guard.find((g) => g.key === 'notepadpp').task);
taskLimit('document');

let versions = '';
try {
  const v = fs.readFileSync(path.join(dir, 'guard-versions.txt'), 'utf8');
  const pick = (re) => (v.match(re) || [])[1];
  const list = [
    ['7-Zip', pick(/7-Zip ([\d.]+)/)],
    ['Notepad++', pick(/npp\.([\d.]+)\.portable/)],
    ['SumatraPDF', pick(/sumatrapdf\.portable v([\d.]+)/i)],
    ['JPEGView', pick(/JPEGView_([\d.]+)\.zip/)],
    ['MPC-HC', pick(/MPC-HC\.([\d.]+)\.x64/)],
    ['Sublime Text', pick(/sublimetext4 v([\d.]+)/i)],
    ['Krita', pick(/krita v([\d.]+)/i)],
    ['Inkscape', pick(/inkscape v([\d.]+)/i)],
  ].filter(([, n]) => n).map(([name, n]) => `${name} ${n}`);
  if (list.length) versions = ` Versions weighed: ${list.join(', ')}; all 64-bit.`;
} catch { /* no version list in this run */ }

const guardBlock = [
  'Each program open with nothing loaded, then holding a real document:',
  '',
  guardRows.join('\n'),
  '',
  'And at work, where the work could be started and undone from a script:',
  '',
  taskRows.join('\n'),
  '',
  `Weighed in [this CI run](${runUrl}) on GitHub's \`windows-latest\` machine.${versions}`,
].join('\n');
fill('skills/onemeg/references/classes.md', 'oldguard', guardBlock);
fill('README.md', 'oldguard', guardBlock);

const over = maybe('jot-overload');
if (jotTask && jotTask.keptBytes != null) {
  const overText = over && over.keptBytes != null
    ? ` Given ten times that note, it keeps ${size(over.keptBytes)} and its window stalls for ${over.freezeMs} ms: over its class on both, and the scale says so.`
    : '';
  fill('README.md', 'atwork', `Pasting in a 100 KB note, saving it and deleting it again takes Jot from ${size(jotTask.privateBytes)} to a peak of **${size(jotTask.peakPrivateBytes)}**. Afterwards it holds ${size(jotTask.keptBytes)} more than before, and its window never took longer than ${jotTask.freezeMs} ms to answer.${overText}`);
}

const scroll = maybe('scroll');
if (scroll && scroll.keptBytes != null) {
  fill('README.md', 'scroll', `Scroll, the other example, opens a 1 GB log of 10.7 million lines and never holds more than **${size(scroll.peakPrivateBytes)}**. While it counts those lines its window never takes longer than ${scroll.freezeMs} ms to answer.`);
}

const beforeDialog = maybe('scroll-dialog-before');
const afterDialog = maybe('scroll-dialog-after');
if (beforeDialog && afterDialog) {
  fill('skills/onemeg/example-viewer/README.md', 'dialog', `  Measured in CI: with a 1 GB log open Scroll holds ${size(beforeDialog.privateBytes)}. Open the
  system's file dialog once and close it again, and it holds ${size(afterDialog.privateBytes)}. The
  dialog's own libraries stay behind, which is why they are not loaded
  before they are asked for.`);
}
if (fs.existsSync(path.join(dir, 'scroll.png'))) {
  fs.copyFileSync(path.join(dir, 'scroll.png'), path.join(root, 'assets', 'scroll.png'));
}

// ---- memory chart
const W = 760, LEFT = 236, BAR = 400, ROW = 38, TOP = 58;
const H = TOP + ROW * programs.length + 44;
const max = Math.max(...programs.map((p) => p.m.privateBytes));
const svg = [
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}" width="${W}" height="${H}" role="img" aria-labelledby="t d">`,
  '<title id="t">Idle memory of Jot next to the same window built other ways</title>',
  `<desc id="d">${programs.map((p) => `${p.chart} ${mb(p.m.privateBytes)} MB`).join('; ')}. Measured by onemeg in CI.</desc>`,
  '<style>',
  'text{font-family:system-ui,-apple-system,"Segoe UI",Roboto,sans-serif;fill:#24292f}',
  '.h{font-size:16px;font-weight:600}.s{font-size:12px;fill:#57606a}.n{font-size:14px}.v{font-size:14px;font-weight:600}',
  '.bar{fill:#afb8c1}.jot{fill:#d9431e}.jv{fill:#d9431e}',
  '@media (prefers-color-scheme:dark){text{fill:#e6edf3}.s{fill:#8b949e}.bar{fill:#484f58}.jot,.jv{fill:#ff6a3d}}',
  '</style>',
  '<text class="h" x="0" y="20">Idle memory, in MB</text>',
  '<text class="s" x="0" y="40">The same small window, built different ways. Lower is lighter.</text>',
];
programs.forEach((p, i) => {
  const y = TOP + i * ROW;
  const w = Math.max(3, Math.round((p.m.privateBytes / max) * BAR * 10) / 10);
  svg.push(`<text class="n" x="${LEFT - 14}" y="${y + 19}" text-anchor="end">${p.chart}</text>`);
  svg.push(`<rect class="${p.strong ? 'jot' : 'bar'}" x="${LEFT}" y="${y + 4}" width="${w}" height="22" rx="3"/>`);
  svg.push(`<text class="v${p.strong ? ' jv' : ''}" x="${LEFT + w + 10}" y="${y + 20}">${mb(p.m.privateBytes)}</text>`);
});
svg.push(`<text class="s" x="0" y="${H - 10}">Weighed by onemeg in CI on GitHub's windows-latest machine. Private memory in RAM, summed over every process the app starts.</text>`, '</svg>');
fs.writeFileSync(path.join(root, 'assets/memory-comparison.svg'), `${svg.join('\n')}\n`);

// ---- scorecard cards
const card = (json, out, caption) => execFileSync(process.execPath, [path.join(root, 'scripts/scorecard-svg.mjs'), json, path.join(root, 'assets/scorecards', out), caption], { stdio: 'inherit' });
card(path.join(dir, 'jot-scorecard.json'), 'onemeg-jot.svg', 'onemeg weighing Jot, the example app, at rest and at work');
card(path.join(dir, 'electron-scorecard.json'), 'onemeg-electron.svg', 'onemeg weighing an empty Electron window');
card(path.join(dir, 'webview2-scorecard.json'), 'onemeg-webview2.svg', 'onemeg weighing an empty window that hosts the system web view');
if (fs.existsSync(path.join(dir, 'scroll-scorecard.json'))) {
  card(path.join(dir, 'scroll-scorecard.json'), 'onemeg-scroll.svg', 'onemeg weighing Scroll while it opens and reads a 1 GB log');
}
if (fs.existsSync(path.join(dir, 'jot-overload-scorecard.json'))) {
  card(path.join(dir, 'jot-overload-scorecard.json'), 'onemeg-jot-overload.svg', 'onemeg weighing Jot with ten times the note it is built for');
}
console.log('README, toolkit guide, class guide, chart and cards updated.');
