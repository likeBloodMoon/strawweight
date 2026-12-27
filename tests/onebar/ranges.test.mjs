import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { site, noise, page, SCALE } from './helpers.mjs';
import { RANGES, resolveLimits, rangeThatHolds, weighDir, compareReports } from '../../skills/onebar/scripts/weigh.mjs';

const run = (args, opts = {}) => spawnSync(process.execPath, [SCALE, ...args], { encoding: 'utf8', env: { ...process.env, NO_COLOR: '1' }, ...opts });
const limits = (flags, file = {}) => {
  const { bars, budget, maxRequests, from } = resolveLimits(flags, file);
  return [bars, budget, maxRequests, from];
};
/** A page that asks for `count` pictures of `size` bytes each. */
const pictures = (count, size, extra = {}) => site({
  'index.html': Array.from({ length: count }, (_, i) => `<img src="${i}.webp">`).join(''),
  ...Object.fromEntries(Array.from({ length: count }, (_, i) => [`${i}.webp`, noise(size, i + 1)])),
  ...extra,
});

test('ranges get roomier in order, and the lightest one that holds a page is found', () => {
  for (let i = 1; i < RANGES.length; i++) {
    assert.ok(RANGES[i].budget > RANGES[i - 1].budget && RANGES[i].maxRequests > RANGES[i - 1].maxRequests);
  }
  assert.equal(rangeThatHolds(100_000, 10).bars, 1);
  assert.equal(rangeThatHolds(100_001, 10).bars, 2);
  assert.equal(rangeThatHolds(50_000, 11).bars, 2, 'requests count too');
  assert.equal(rangeThatHolds(9_000_000, 1), null);
});

test('nobody chose a limit, a range, a number: each is told apart', () => {
  assert.deepEqual(limits({}), [1, 100_000, 10, 'default']);
  assert.deepEqual(limits({}, { bars: 3 }), [3, 1_000_000, 40, 'onebar.json']);
  assert.deepEqual(limits({ bars: 2 }), [2, 300_000, 20, 'command line']);
  assert.deepEqual(limits({}, { budget: 450_000 }), [null, 450_000, 40, 'onebar.json']);
});

test('the request limit follows the weight unless someone set it', () => {
  assert.equal(limits({ budget: 60_000 })[2], 10);
  assert.equal(limits({ budget: 200_000 })[2], 20);
  assert.equal(limits({ budget: 9_000_000 })[2], 75, 'past the last range, its count is kept');
  assert.equal(limits({ budget: 9_000_000, maxRequests: 200 })[2], 200);
  assert.deepEqual(limits({}, { bars: 3, budget: 500_000 }), [null, 500_000, 40, 'onebar.json'], 'one number of your own inside a range');
});

test('a flag starts afresh instead of mixing with the file', () => {
  const file = { bars: 4, maxRequests: 3 };
  assert.deepEqual(limits({ bars: 2 }, file), [2, 300_000, 20, 'command line']);
  assert.deepEqual(limits({ budget: 80_000 }, file), [null, 80_000, 10, 'command line']);
  assert.deepEqual(limits({ maxRequests: 9 }, file), [null, 2_500_000, 9, 'command line'], 'a request limit alone keeps the weight');
});

test('a bigger budget in onebar.json can be spent on more than ten files', () => {
  const dir = pictures(15, 15_000, { 'onebar.json': '{ "budget": "250kb" }' });
  const r = run([dir]);
  assert.equal(r.status, 0, r.stdout);
  assert.match(r.stdout, /own limits · budget 250\.0 kB per page · 20 requests/);
});

test('one page with its own range or weight, the rest as they were', async () => {
  const dir = site({
    'index.html': '<p>x</p>',
    'gallery.html': Array.from({ length: 15 }, (_, i) => `<img src="${i}.webp">`).join(''),
    ...Object.fromEntries(Array.from({ length: 15 }, (_, i) => [`${i}.webp`, noise(15_000, i + 1)])),
  });
  for (const own of [{ budget: '250kb' }, { bars: 2 }]) {
    fs.writeFileSync(path.join(dir, 'onebar.json'), JSON.stringify({ pages: { 'gallery.html': own } }));
    const r = run([dir, '--json']);
    assert.equal(r.status, 0, r.stdout);
    const report = JSON.parse(r.stdout);
    assert.equal(page(report, '/gallery.html').maxRequests, 20);
    assert.equal(page(report, '/index.html').maxRequests, 10);
  }
  // A request limit someone wrote down for the whole site is theirs, and holds here too.
  fs.writeFileSync(path.join(dir, 'onebar.json'), JSON.stringify({ requests: 10, pages: { 'gallery.html': { budget: '250kb' } } }));
  assert.equal(run([dir]).status, 1);
});

test('the scorecard says when nobody chose the limit', () => {
  assert.match(run([pictures(1, 10)]).stdout, /1 bar \(default, nobody chose\)/);
  assert.match(run([pictures(1, 10), '--bars', '1']).stdout, /onebar · 1 bar · budget/);
});

test('a page over its limit is told which range would hold it', () => {
  const over = run([pictures(3, 100_000)]);
  assert.equal(over.status, 1);
  assert.match(over.stdout, /fits: 3 bars \(1\.00 MB, 40 requests\), if whoever owns the limit wants that/);
  assert.match(run([pictures(2, 1_500_000)]).stdout, /fits: no range; it would need its own number/);
  assert.doesNotMatch(run([pictures(1, 1000)]).stdout, /fits:/);
});

test('onebar ranges prints every range', () => {
  const r = run(['ranges']);
  assert.equal(r.status, 0);
  for (const { bars } of RANGES) assert.match(r.stdout, new RegExp(`^${bars} bars? `, 'm'));
});

test('--save and --compare show what a page gained', () => {
  const dir = site({ 'index.html': '<img src="a.webp">', 'old.html': '<p>x</p>', 'a.webp': noise(5000), 'b.webp': noise(7000) });
  const saved = path.join(site({ 'x.txt': '' }), 'last.json');
  assert.equal(run([dir, '--save', saved]).status, 0);
  assert.match(run([dir, '--compare', saved]).stdout, /the same as last time/);
  fs.writeFileSync(path.join(dir, 'index.html'), '<img src="a.webp"><img src="b.webp">');
  fs.renameSync(path.join(dir, 'old.html'), path.join(dir, 'fresh.html'));
  const r = run([dir, '--compare', saved, '--save', saved]);
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /\+7\.0 kB and \+1 req since last time: \/b\.webp \+7\.0 kB \(new\)/);
  assert.match(r.stdout, /a new page since last time/);
  assert.match(r.stdout, /\/old\.html was here last time and is gone/);
  assert.match(run([dir, '--compare', saved]).stdout, /the same as last time/, 'the same file can be read and then written');
});

test('a file that shrank and one that left are both told', async () => {
  const dir = site({ 'index.html': '<img src="a.webp"><img src="b.webp">', 'a.webp': noise(5000), 'b.webp': noise(7000) });
  const before = await weighDir(dir);
  fs.writeFileSync(path.join(dir, 'a.webp'), noise(2000));
  fs.writeFileSync(path.join(dir, 'index.html'), '<img src="a.webp">            ');
  const { change } = compareReports(await weighDir(dir), before).pages[0];
  assert.equal(change.requests, -1);
  assert.deepEqual(change.files.slice(0, 2), [{ path: '/b.webp', bytes: -7000, is: 'gone' }, { path: '/a.webp', bytes: -3000 }]);
});

test('reports that were not weighed the same way are not compared', () => {
  const dir = pictures(1, 100);
  const saved = path.join(site({ 'x.txt': '' }), 'last.json');
  run([dir, '--encoding', 'br', '--save', saved]);
  const r = run([dir, '--compare', saved]);
  assert.equal(r.status, 2);
  assert.match(r.stderr, /weighed another way/);
  fs.writeFileSync(saved, '{"tool":"something else"}');
  assert.match(run([dir, '--compare', saved]).stderr, /not a report saved by onebar/);
  assert.equal(run([dir, '--compare', '/no/such/file']).status, 2);
});

test('settings that make no sense are told, never skipped', () => {
  const cases = [
    [{ bars: 5 }, /"bars" has to be 1, 2, 3 or 4/],
    [{ budget: 'a lot' }, /"budget": not a size/],
    [{ requests: 'many' }, /"requests" needs a whole number/],
    [{ requests: -1 }, /"requests" needs a whole number/],
    [{ requests: null }, /"requests" needs a whole number/],
    [{ ignore: 'drafts/**' }, /"ignore" has to be a list/],
    [{ pages: ['/a.html'] }, /"pages" has to be an object/],
    [{ pages: { '/a.html': '800kb' } }, /page \/a\.html has to be an object/],
    [{ pages: { '/a.html': { requests: 1.5 } } }, /page \/a\.html: "requests" needs a whole number/],
  ];
  for (const [config, message] of cases) {
    const r = run([site({ 'index.html': '<p>x</p>', 'onebar.json': JSON.stringify(config) })]);
    assert.equal(r.status, 2, JSON.stringify(config));
    assert.match(r.stderr, message);
  }
  assert.equal(run([pictures(1, 10), '--bars', '0']).status, 2);
  assert.equal(run([pictures(1, 10), '--requests', '']).status, 2);
});
