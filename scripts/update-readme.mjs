#!/usr/bin/env node
// Rebuilds everything in the README that comes from a CI run: the scorecard cards,
// the memory chart and the comparison table (also the table in the toolkit guide).
//
//   node scripts/update-readme.mjs <folder with the run's *-scorecard.json> <url of the run>
//
// Download the folder with:  gh run download <run id> --name windows-scorecards
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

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
card(path.join(dir, 'jot-scorecard.json'), 'onemeg-jot.svg', 'onemeg weighing Jot, the example app');
card(path.join(dir, 'electron-scorecard.json'), 'onemeg-electron.svg', 'onemeg weighing an empty Electron window');
card(path.join(dir, 'webview2-scorecard.json'), 'onemeg-webview2.svg', 'onemeg weighing an empty window that hosts the system web view');
console.log('README, toolkit guide, chart and cards updated.');
