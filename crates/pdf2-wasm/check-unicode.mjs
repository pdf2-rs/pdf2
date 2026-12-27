// Node-side checks for Unicode text pages and form appearances.

import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const fixtures = join(here, '..', '..', 'tests', 'fixtures');
const require = createRequire(import.meta.url);
const wasm = require(join(here, 'pkg-node', 'pdf2_wasm.js'));

function expect(condition, message) {
  if (!condition) throw new Error(message);
}
function refuses(action, message) {
  let threw = false;
  try {
    action();
  } catch {
    threw = true;
  }
  expect(threw, message);
}

expect(Math.abs(wasm.unicodeTextWidth('你好', 12) - 24) < 0.01, 'unicodeTextWidth measures CJK full-width glyphs');
expect(wasm.unicodeTextWidth('नमस्ते', 12) > wasm.unicodeTextWidth('abc', 12), 'unicodeTextWidth uses shaped Devanagari advances');
expect(Math.abs(wasm.unicodeTextWidth('😀', 12) - 12) < 0.01, 'unicodeTextWidth measures supplementary full-width glyphs');
expect(Math.abs(wasm.unicodeTextWidth('𐐀', 12) - 6) < 0.01, 'unicodeTextWidth measures supplementary half-width glyphs');

const builder = new wasm.PdfBuilder();
const lines = [
  ['Привет, мир!', 700, 18],
  ['你好，世界！', 660, 18],
  ['こんにちは世界！', 620, 18],
  ['مرحبا بالعالم!', 580, 18],
  ['नमस्ते दुनिया!', 540, 18],
  ['😀 𠀀 𐐀', 500, 18],
].map(([text, y, size]) => ({ text, x: 56, y, size }));
builder.addTextPage(612, 792, lines);
const page = wasm.open(builder.save(), undefined);
expect(page.pageCount() === 1, 'addTextPage appends one page');
let emojiError;
try {
  builder.addTextPage(612, 792, [{ text: '😀🏽\u{E0100}', x: 56, y: 460, size: 18 }]);
} catch (error) {
  emojiError = error;
}
expect(emojiError?.code === 'unsupported', 'emoji modifier refusal has a structured code');
expect(emojiError?.what?.includes('emoji modifier'), 'emoji modifier refusal names the missing shaper');
expect(wasm.open(builder.save(), undefined).pageCount() === 1, 'emoji modifier refusal does not append a page');
const text = page.text(0);
for (const line of lines) {
  expect(text.includes(line.text), `addTextPage text extracts ${line.text}: ${text}`);
}
refuses(
  () => builder.addTextPage(612, 792, 'not an array'),
  'addTextPage refuses a non-array',
);
refuses(
  () => builder.addTextPage(612, 792, [{ text: 'x', x: 0, y: 0, size: 0 }]),
  'addTextPage refuses a non-positive font size',
);
refuses(
  () => builder.addTextPage(612, 792, [{ text: 'x', x: Number.NaN, y: 0, size: 12 }]),
  'addTextPage refuses a non-finite coordinate',
);
const opened = wasm.open(readFileSync(join(fixtures, 'text.pdf')), undefined);
const edited = wasm.open(opened.addTextPage(612, 792, lines), undefined);
expect(edited.pageCount() === 2, 'addTextPage appends a page to an opened document');
expect(edited.text(0).includes('Hello, PDF 2.0'), 'addTextPage preserves the original page');
for (const line of lines) {
  expect(edited.text(1).includes(line.text), `opened addTextPage extracts ${line.text}`);
}
expect(edited.text(1).includes('😀 𠀀 𐐀'), 'opened addTextPage extracts supplementary text');
refuses(
  () => opened.addTextPage(612, 792, [{ text: 'x', x: 0, y: 0, size: 0 }]),
  'opened addTextPage refuses a non-positive font size',
);
refuses(() => opened.addTextPage(0, 792, []), 'opened addTextPage refuses a zero width');
const form = wasm.open(readFileSync(join(fixtures, 'forms-fill.pdf')), undefined);
const value = 'ййй 你好 مرحبا';
const filled = wasm.open(form.fillText('Name.First', value, undefined), undefined);
const field = filled.formFields().find((item) => item.name === 'Name.First');
expect(field?.value === value, `Unicode form value round-trips: ${JSON.stringify(field)}`);
expect(filled.pageCount() === 1, 'filled document remains valid');

console.log('unicode checks passed');
