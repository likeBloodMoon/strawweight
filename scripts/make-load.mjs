#!/usr/bin/env node
// Makes the documents the old guard is weighed with: a big text file, a folder of many
// files, a long PDF, a large picture and a dense drawing. Everything is generated, so every run uses
// exactly the same load.
//
//   node scripts/make-load.mjs <output folder>
import fs from 'node:fs';
import path from 'node:path';

const out = process.argv[2];
if (!out) {
  console.error('usage: node scripts/make-load.mjs <output folder>');
  process.exit(2);
}
fs.mkdirSync(out, { recursive: true });

const sentence = 'The quick brown fox jumps over the lazy dog and makes a note of it.';

// 5 MB of ordinary text, about 60,000 lines.
{
  const lines = [];
  let bytes = 0;
  for (let n = 1; bytes < 5 * 1024 * 1024; n++) {
    const line = `${n}. ${sentence} ${sentence}`;
    lines.push(line);
    bytes += line.length + 2;
  }
  fs.writeFileSync(path.join(out, 'big.txt'), lines.join('\r\n'));
}

// A folder of 5,000 small files.
{
  const dir = path.join(out, 'many');
  fs.mkdirSync(dir, { recursive: true });
  for (let n = 1; n <= 5000; n++) {
    fs.writeFileSync(path.join(dir, `file-${String(n).padStart(5, '0')}.txt`), `${n}\n`);
  }
}

// A 300-page PDF of plain text.
{
  const PAGES = 300;
  const LINES = 48;
  const objects = [];
  const add = (body) => objects.push(body);
  add('<< /Type /Catalog /Pages 2 0 R >>');
  add(''); // the page tree, filled in below
  add('<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>');
  const kids = [];
  for (let p = 1; p <= PAGES; p++) {
    const text = [`BT /F1 11 Tf 14 TL 72 760 Td (Page ${p} of ${PAGES}) Tj T*`];
    for (let l = 1; l <= LINES; l++) text.push(`(${l}. ${sentence}) Tj T*`);
    text.push('ET');
    const stream = text.join('\n');
    add(`<< /Length ${stream.length} >>\nstream\n${stream}\nendstream`);
    const content = objects.length;
    add(`<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 3 0 R >> >> /Contents ${content} 0 R >>`);
    kids.push(`${objects.length} 0 R`);
  }
  objects[1] = `<< /Type /Pages /Count ${PAGES} /Kids [${kids.join(' ')}] >>`;
  let file = '%PDF-1.4\n';
  const offsets = [];
  objects.forEach((body, i) => {
    offsets.push(file.length);
    file += `${i + 1} 0 obj\n${body}\nendobj\n`;
  });
  const xref = file.length;
  file += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  for (const at of offsets) file += `${String(at).padStart(10, '0')} 00000 n \n`;
  file += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  fs.writeFileSync(path.join(out, 'book.pdf'), file, 'latin1');
}

// A 12-megapixel picture (4000 x 3000), as an uncompressed BMP.
{
  const W = 4000;
  const H = 3000;
  const data = W * H * 3; // rows of 12,000 bytes need no padding
  const bmp = Buffer.alloc(54 + data);
  bmp.write('BM', 0, 'latin1');
  bmp.writeUInt32LE(54 + data, 2);
  bmp.writeUInt32LE(54, 10);
  bmp.writeUInt32LE(40, 14);
  bmp.writeInt32LE(W, 18);
  bmp.writeInt32LE(H, 22);
  bmp.writeUInt16LE(1, 26);
  bmp.writeUInt16LE(24, 28);
  bmp.writeUInt32LE(data, 34);
  let at = 54;
  let seed = 12345;
  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      seed = (seed * 1103515245 + 12345) & 0x7fffffff;
      const grain = (seed >> 16) & 15;
      bmp[at++] = ((x * 255) / W + grain) & 255;
      bmp[at++] = ((y * 255) / H + grain) & 255;
      bmp[at++] = (((x + y) * 255) / (W + H) + grain) & 255;
    }
  }
  fs.writeFileSync(path.join(out, 'photo.bmp'), bmp);
}

// A drawing of 5,000 curves.
{
  let seed = 7;
  const next = (n) => { seed = (seed * 48271) % 2147483647; return seed % n; };
  const at = () => `${next(4000)} ${next(4000)}`;
  const curves = Array.from({ length: 5000 }, () => `<path d="M${at()}C${at()} ${at()} ${at()}" stroke="#${next(4096).toString(16).padStart(3, '0')}"/>`);
  fs.writeFileSync(path.join(out, 'drawing.svg'), `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4000 4000" fill="none" stroke-width="3">${curves.join('')}</svg>`);
}

console.log(`load written to ${out}: big.txt (5 MB), many/ (5,000 files), book.pdf (300 pages), photo.bmp (4000 x 3000), drawing.svg (5,000 curves)`);
