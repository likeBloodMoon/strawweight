// The weight classes as the scale has them, read from its source, so that no table in
// the documentation has to repeat a number by hand.
import fs from 'node:fs';

const MB = 1024 * 1024;

export function readClasses() {
  const source = fs.readFileSync(new URL('../skills/onemeg/scale/src/budget.rs', import.meta.url), 'utf8');
  const list = /pub const CLASSES: \[Class; \d+\] = \[([\s\S]*?)\n\];/.exec(source)[1];
  return [...list.matchAll(/Class \{([^}]*)\}/g)].map(([, body]) => {
    const c = {};
    for (const [, key, text, number, unit] of body.matchAll(/(\w+): (?:"([^"]*)"|(\d+)?(?: \* )?(MB)?),?/g)) {
      c[key] = text ?? Number(number ?? 1) * (unit ? MB : 1);
    }
    return c;
  });
}

/** A limit the way the tables write it: 1 MB, 750 MB. */
export const whole = (bytes) => `${bytes / MB} MB`;
