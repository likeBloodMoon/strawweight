import test from 'node:test';
import assert from 'node:assert/strict';
import path from 'node:path';
import { REPO, DEFAULTS } from './helpers.mjs';
import { weighDir } from '../../skills/onebar/scripts/weigh.mjs';

test('the example site passes at the default budget, with room to spare', async () => {
  const report = await weighDir(path.join(REPO, 'skills/onebar/example-site'), DEFAULTS);
  assert.equal(report.pages.length, 3);
  assert.equal(report.pass, true);
  for (const p of report.pages) {
    assert.deepEqual(p.problems, [], p.page);
    assert.ok(p.bytes < 50_000, `${p.page} weighs ${p.bytes}`);
    assert.ok(p.files.some((f) => f.kind === 'font'), 'the web font is followed and counted');
  }
});
