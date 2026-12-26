import test from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { site, noise, SCALE } from './helpers.mjs';

const run = (args, opts = {}) => spawnSync(process.execPath, [SCALE, ...args], { encoding: 'utf8', env: { ...process.env, NO_COLOR: '1' }, ...opts });

const light = () => site({ 'index.html': '<!doctype html><title>ok</title><p>hello</p>' });
const heavy = () => site({ 'index.html': '<img src="big.webp">', 'big.webp': noise(150_000) });

test('exit 0 and a scorecard when every page is under budget', () => {
  const r = run([light()]);
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /PASS\s+\/index\.html/);
  assert.match(r.stdout, /1 page, all under budget/);
});

test('exit 1 when a page is over budget, naming the heaviest file', () => {
  const r = run([heavy()]);
  assert.equal(r.status, 1);
  assert.match(r.stdout, /OVER\s+\/index\.html/);
  assert.match(r.stdout, /150\.0 kB\s+\/big\.webp/);
  assert.match(r.stdout, /1 of 1 page over budget/);
});

test('exit 2 on usage errors', () => {
  assert.equal(run([]).status, 2);
  assert.equal(run(['/definitely/not/here']).status, 2);
  assert.equal(run([light(), '--budget', 'lots']).status, 2);
  assert.equal(run([light(), '--frobnicate']).status, 2);
  assert.equal(run([site({ 'a.txt': 'x' })]).status, 2);
});

test('--help prints usage and exits 0', () => {
  const r = run(['--help']);
  assert.equal(r.status, 0);
  assert.match(r.stdout, /usage: onebar/i);
});

test('--json prints a machine-readable report', () => {
  const r = run([heavy(), '--json']);
  assert.equal(r.status, 1);
  const out = JSON.parse(r.stdout);
  assert.equal(out.tool, 'onebar');
  assert.equal(out.pass, false);
  assert.equal(out.options.budget, 100_000);
  assert.equal(out.pages[0].page, '/index.html');
  assert.equal(out.pages[0].problems[0].type, 'over-budget');
});

test('flags change the budget and request limit', () => {
  assert.equal(run([heavy(), '--budget', '200kb']).status, 0);
  assert.equal(run([heavy(), '--budget=200kb']).status, 0);
  assert.equal(run([light(), '--requests', '0']).status, 1);
});

test('onebar.json in the site folder sets options; flags win over it', () => {
  const dir = site({
    'index.html': '<img src="big.webp">',
    'gallery.html': '<img src="huge.webp">',
    'drafts/x.html': '<img src="missing.webp">',
    'big.webp': noise(150_000),
    'huge.webp': noise(300_000),
    'onebar.json': JSON.stringify({ budget: '200kb', ignore: ['drafts/**'], pages: { '/gallery.html': { budget: '400kb' } } }),
  });
  const ok = run([dir]);
  assert.equal(ok.status, 0, ok.stdout);
  assert.match(ok.stdout, /budget 200\.0 kB/);
  const strict = run([dir, '--budget', '100kb']);
  assert.equal(strict.status, 1);
  assert.match(strict.stdout, /PASS\s+\/gallery\.html/); // the page override still applies
});

test('a broken onebar.json is a usage error, not a silent default', () => {
  const dir = site({ 'index.html': '<p>x</p>', 'onebar.json': '{ budget: nope' });
  const r = run([dir]);
  assert.equal(r.status, 2);
  assert.match(r.stderr, /onebar\.json/);
});

test('--verbose lists every file; problems are always shown', () => {
  const dir = site({ 'index.html': '<link rel="stylesheet" href="s.css"><script src="https://cdn.example.com/x.js"></script>', 's.css': 'a{}' });
  const r = run([dir, '--verbose']);
  assert.equal(r.status, 1);
  assert.match(r.stdout, /\/s\.css/);
  assert.match(r.stdout, /cdn\.example\.com/);
  const warn = run([dir, '--external', 'warn']);
  assert.equal(warn.status, 0);
  assert.match(warn.stdout, /cdn\.example\.com/);
});

test('a misspelt setting in onebar.json is a usage error, not a silent default', () => {
  const dir = site({ 'index.html': '<p>x</p>', 'onebar.json': JSON.stringify({ bugdet: '50kb' }) });
  const r = run([dir]);
  assert.equal(r.status, 2, r.stdout);
  assert.match(r.stderr, /unknown setting "bugdet"/);
  const inPage = site({ 'index.html': '<p>x</p>', 'onebar.json': JSON.stringify({ pages: { '/index.html': { budgte: '50kb' } } }) });
  const r2 = run([inPage]);
  assert.equal(r2.status, 2, r2.stdout);
  assert.match(r2.stderr, /unknown setting "budgte"/);
});

test('an onebar.json that is there but cannot be read is a usage error', () => {
  const dir = site({ 'index.html': '<p>x</p>', 'onebar.json/placeholder': 'a folder where the file should be' });
  const r = run([dir]);
  assert.equal(r.status, 2, r.stdout);
  assert.match(r.stderr, /onebar\.json could not be read/);
});

test('the scorecard marks script-loaded weight with a warning, not a failure', () => {
  const dir = site({ 'index.html': '<script src="app.js"></script>', 'app.js': 'fetch("/more.json")' });
  const r = run([dir]);
  assert.equal(r.status, 0, r.stdout);
  assert.match(r.stdout, /! .*fetch in \/app\.js/);
});
