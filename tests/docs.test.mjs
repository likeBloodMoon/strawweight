// The documentation repeats numbers the scales enforce. These tests make sure it repeats
// the right ones, and that links and version numbers hold.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { REPO, SCALE } from './onebar/helpers.mjs';
import { RANGES, VERSION, barsText, resolveLimits } from '../skills/onebar/scripts/weigh.mjs';
import { readClasses, whole } from '../scripts/limits.mjs';

const read = (file) => fs.readFileSync(path.join(REPO, file), 'utf8');
const tracked = execFileSync('git', ['ls-files', '-co', '--exclude-standard'], { cwd: REPO, encoding: 'utf8' }).split('\n').filter((f) => f && fs.existsSync(path.join(REPO, f)));
const docs = tracked.filter((f) => f.endsWith('.md'));

/** The rows of a table that start with this bold name, their cells without markup. */
const rows = (text, name) => text.split(/\r?\n/).filter((l) => l.startsWith(`| **${name}**`)).map((l) => l.split('|').slice(1, -1).map((c) => c.replace(/\*\*/g, '').trim()));
const plain = (bytes) => (bytes < 1e6 ? `${bytes / 1e3} kB` : `${bytes / 1e6} MB`);

test('every table of ranges says what onebar enforces', () => {
  for (const file of ['README.md', 'skills/onebar/SKILL.md', 'skills/onebar/references/ranges.md']) {
    for (const r of RANGES) {
      const [row] = rows(read(file), barsText(r.bars));
      assert.ok(row, `${file} has no row for ${barsText(r.bars)}`);
      assert.deepEqual(row.slice(1, 4), [plain(r.budget), String(r.maxRequests), `${(r.budget * 8) / 1_600_000} s`], file);
      assert.ok(r.about.startsWith(row[4]) || row[4] === r.about, `${file}: ${row[4]}`);
    }
  }
});

test('every table of classes says what onemeg enforces', () => {
  const classes = readClasses();
  assert.ok(classes.length >= 4);
  for (const file of ['README.md', 'skills/onemeg/SKILL.md', 'skills/onemeg/references/classes.md']) {
    for (const c of classes) {
      const [row] = rows(read(file), c.name);
      assert.ok(row, `${file} has no row for ${c.name}`);
      assert.deepEqual(row.slice(1), [c.about, whole(c.max_file), whole(c.max_memory), whole(c.max_peak), whole(c.max_kept), `${c.max_startup_ms} ms`], file);
    }
  }
});

test('the example in the README is what the scale prints', () => {
  const site = path.join(REPO, 'skills/onebar/example-site');
  const printed = execFileSync(process.execPath, [SCALE, site, '--no-color'], { encoding: 'utf8' }).trim();
  assert.ok(read('README.md').replace(/\r/g, '').includes(printed), `not in the README:\n${printed}`);
});

test('the numbers the documentation gives for a limit of your own are right', () => {
  assert.equal(resolveLimits({}, { budget: 450_000 }).maxRequests, 40);
  assert.match(read('README.md').replace(/\s+/g, ' '), /allowed 450 kB also gets 40 requests/);
  assert.match(read('skills/onebar/references/ranges.md').replace(/\s+/g, ' '), /holds the weight: 40 for 450 kB/);
});

test('one version everywhere', () => {
  const crate = (name) => /^version = "([^"]+)"/m.exec(read(`skills/onemeg/${name}/Cargo.toml`))[1];
  assert.deepEqual([JSON.parse(read('package.json')).version, JSON.parse(read('.claude-plugin/plugin.json')).version, crate('scale')], [VERSION, VERSION, VERSION]);
});

test('links between files lead somewhere', () => {
  const slug = (heading) => heading.toLowerCase().replace(/[`*]/g, '').replace(/[^\p{L}\p{N}\s_-]/gu, '').trim().replace(/\s/g, '-');
  for (const file of docs) {
    const text = read(file).replace(/^ *```[\s\S]*?^ *```/gm, '');
    const links = [...text.matchAll(/\]\(([^)\s]+)\)/g), ...text.matchAll(/(?:src|href)="([^"]+)"/g)].map((m) => m[1]);
    for (const link of links.filter((l) => !/^[a-z]+:/i.test(l))) {
      const [target, anchor] = link.split('#');
      const full = target ? path.join(REPO, path.dirname(file), target) : path.join(REPO, file);
      assert.ok(fs.existsSync(full), `${file}: ${link} does not exist`);
      if (anchor) {
        const headings = [...fs.readFileSync(full, 'utf8').matchAll(/^#+ (.+)$/gm)].map((m) => slug(m[1]));
        assert.ok(headings.includes(anchor), `${file}: ${link} has no such heading`);
      }
    }
  }
});

test('files a skill tells the agent to read are in the skill', () => {
  for (const skill of ['onebar', 'onemeg']) {
    for (const file of docs.filter((f) => f.startsWith(`skills/${skill}/`) && !f.includes('example-'))) {
      for (const [, name] of read(file).matchAll(/`((?:references|scripts|example-[a-z]+|scale)\/[\w./-]*)`/g)) {
        // What a build makes is not there before the build.
        if (name.includes('/target/')) continue;
        assert.ok(fs.existsSync(path.join(REPO, 'skills', skill, name)), `${file} names ${name}`);
      }
    }
  }
});

test('skill headers fit the format agents read', () => {
  for (const skill of ['onebar', 'onemeg']) {
    const [, header] = /^---\r?\n([\s\S]*?)\r?\n---/.exec(read(`skills/${skill}/SKILL.md`));
    const field = (name) => new RegExp(`^${name}: (.*)$`, 'm').exec(header)[1].trim();
    assert.equal(field('name'), skill);
    assert.ok(field('description').length <= 1024, `${skill}: the description is ${field('description').length} characters, 1024 is the most`);
    assert.doesNotMatch(field('description'), /: /, 'a colon and a space would need quotes around the whole text');
  }
});

test('the settings files shown in the documentation are ones the scale accepts', () => {
  const known = { onebar: ['bars', 'budget', 'requests', 'encoding', 'external', 'ignore', 'pages'], onemeg: ['class', 'task', 'taskTimeout', 'maxFile', 'maxMemory', 'maxPeak', 'maxKept', 'maxCpu', 'maxFreeze', 'maxStartup', 'settle', 'settleMax', 'sample'] };
  let seen = 0;
  for (const file of docs) {
    for (const [, block] of read(file).matchAll(/^ *```json\r?\n([\s\S]*?)^ *```/gm)) {
      const keys = Object.keys(JSON.parse(block));
      assert.ok(Object.values(known).some((list) => keys.every((k) => list.includes(k))), `${file}: ${keys}`);
      seen++;
    }
  }
  assert.ok(seen > 5);
});
