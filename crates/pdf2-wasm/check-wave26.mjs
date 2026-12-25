// Node-side tests for structured errors and object-based text geometry.
// Imported by check.mjs after pkg-node has been prepared.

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

function simplePdf(objects) {
  let out = '%PDF-2.0\n';
  const offsets = [];
  objects.forEach((body, index) => {
    offsets.push(out.length);
    out += `${index + 1} 0 obj\n${body}\nendobj\n`;
  });
  const xref = out.length;
  out += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  for (const offset of offsets) {
    out += `${String(offset).padStart(10, '0')} 00000 n \n`;
  }
  out += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return new TextEncoder().encode(out);
}

function caught(action, message) {
  try {
    action();
  } catch (error) {
    expect(error instanceof Error, `${message}: throws a JavaScript Error`);
    expect(typeof error.message === 'string' && error.message.length > 0, `${message}: keeps its message`);
    return error;
  }
  throw new Error(`${message}: did not throw`);
}

function structured(action, code, fields, message) {
  const error = caught(action, message);
  expect(error.code === code, `${message}: code ${error.code}, expected ${code}`);
  for (const [key, value] of Object.entries(fields)) {
    expect(error[key] === value, `${message}: ${key} ${error[key]}, expected ${value}`);
  }
  return error;
}

function sameBounds(actual, expected, message) {
  expect(Array.isArray(actual) && actual.length === 4, `${message}: bounds are four numbers`);
  for (let index = 0; index < 4; index += 1) {
    expect(actual[index] === expected[index], `${message}: bound ${index}`);
  }
}

// Core failures retain their Display message and gain stable fields.
const builder = new wasm.PdfBuilder();
builder.addPage();
const malformed = structured(
  () => builder.setPageLastModified(0, 'not-a-date'),
  'malformed',
  { what: 'a PDF date string' },
  'malformed date',
);
expect(
  malformed.message === 'malformed a PDF date string',
  `malformed message changed: ${malformed.message}`,
);

const limited = wasm.open(readFileSync(join(fixtures, 'text.pdf')), undefined);
limited.setDecodedLimit(1);
const limit = structured(
  () => limited.pageContent(0),
  'limit',
  { limit: 1 },
  'decoded-stream limit',
);
expect(typeof limit.what === 'string' && limit.what.length > 0, 'limit names the stream stage');
expect(limit.message.includes('1-byte decoded-stream budget'), `limit message: ${limit.message}`);

const unsupportedDoc = wasm.open(simplePdf([
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>',
  '<< /Type /Font /Subtype /Type0 /BaseFont /MissingEncoding >>',
  '<< /Length 31 >>\nstream\nBT /F1 12 Tf 10 10 Td (A) Tj ET\nendstream',
]), undefined);
structured(
  () => unsupportedDoc.text(0),
  'unsupported',
  { what: 'composite (Type0) fonts without an /Encoding' },
  'unsupported composite font',
);

const form = wasm.open(readFileSync(join(fixtures, 'forms-fill.pdf')), undefined);
const formError = structured(
  () => form.fillText('Missing.Field', 'value', undefined),
  'form',
  {},
  'unknown form field',
);
expect(formError.message.includes('Missing.Field'), `form message: ${formError.message}`);

// Object geometry is exactly the geometry the existing flat accessors expose.
const text = wasm.open(readFileSync(join(fixtures, 'text.pdf')), undefined);
const spanNumbers = text.spans(0);
const spanTexts = text.spanTexts(0);
const spanDetails = text.spanDetails(0);
expect(Array.isArray(spanDetails) && spanDetails.length === spanTexts.length, 'spanDetails count');
for (let index = 0; index < spanDetails.length; index += 1) {
  const detail = spanDetails[index];
  expect(detail.text === spanTexts[index] && detail.page === 0, `spanDetails text/page ${index}`);
  sameBounds(detail.bounds, Array.from(spanNumbers.slice(index * 4, index * 4 + 4)), `spanDetails ${index}`);
}

const glyphNumbers = text.glyphs(0);
const glyphTexts = text.glyphTexts(0);
const glyphDetails = text.glyphDetails(0);
expect(Array.isArray(glyphDetails) && glyphDetails.length === glyphTexts.length, 'glyphDetails count');
for (let index = 0; index < glyphDetails.length; index += 1) {
  const detail = glyphDetails[index];
  const offset = index * 4;
  expect(detail.text === glyphTexts[index] && detail.page === 0, `glyphDetails text/page ${index}`);
  expect(
    detail.x === glyphNumbers[offset] &&
      detail.y === glyphNumbers[offset + 1] &&
      detail.advance === glyphNumbers[offset + 2] &&
      detail.size === glyphNumbers[offset + 3],
    `glyphDetails geometry ${index}`,
  );
}
expect(glyphDetails[0].advance > 0, 'glyphDetails exposes the existing painted advance');

const matchNumbers = text.searchMatches('line');
const matchDetails = text.searchMatchDetails('line');
const searchTexts = text.searchTexts('line');
expect(
  Array.isArray(matchDetails) && matchDetails.length === matchNumbers.length / 6,
  'searchMatchDetails count',
);
for (let index = 0; index < matchDetails.length; index += 1) {
  const detail = matchDetails[index];
  const offset = index * 6;
  expect(detail.page === 0 && detail.text === searchTexts[index], `searchMatchDetails text/page ${index}`);
  sameBounds(detail.bounds, Array.from(matchNumbers.slice(offset, offset + 4)), `searchMatchDetails bounds ${index}`);
  expect(Array.isArray(detail.line) && detail.line.length === 4, `searchMatchDetails line ${index}`);
  expect(
    detail.start === matchNumbers[offset + 4] && detail.end === matchNumbers[offset + 5],
    `searchMatchDetails offsets ${index}`,
  );
  expect(detail.end > detail.start, `searchMatchDetails offset range ${index}`);
}
