// Node-side tests for wave 25: page import at a position, selected page
// import, whole-document merge, extraction and PdfBuilder imports.

import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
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
function simplePdf(objects) {
  let out = '%PDF-2.0\n';
  const offsets = [];
  objects.forEach((body, index) => {
    offsets.push(out.length);
    out += `${index + 1} 0 obj\n${body}\nendobj\n`;
  });
  const xref = out.length;
  out += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  for (const offset of offsets) out += `${String(offset).padStart(10, '0')} 00000 n \n`;
  out += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return new TextEncoder().encode(out);
}
function sizedPage(width, content, extra = '') {
  return simplePdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 ${width} 100] /Contents 4 0 R${extra} >>`,
    `<< /Length ${content.length} >>\nstream\n${content}endstream`,
  ]);
}

const target = simplePdf([
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>',
  '<< /Length 3 >>\nstream\nq Q\nendstream',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 110 100] /Contents 6 0 R >>',
  '<< /Length 3 >>\nstream\nq Q\nendstream',
]);
const source = simplePdf([
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Kids [3 0 R 5 0 R 7 0 R] /Count 3 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 100] /Contents 4 0 R /Annots [9 0 R] >>',
  '<< /Length 3 >>\nstream\nq Q\nendstream',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 310 100] /Contents 6 0 R >>',
  '<< /Length 3 >>\nstream\nq Q\nendstream',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 320 100] /Contents 10 0 R >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 100] >>',
  '<< /Type /Annot /Subtype /Text /Rect [10 10 40 40] /Contents (note) /P 3 0 R >>',
  '<< /Length 3 >>\nstream\nq Q\nendstream',
]);

const doc = wasm.open(target, undefined);
const widths = (opened) => {
  const out = [];
  for (let index = 0; index < opened.pageCount(); index += 1) {
    out.push(Math.round(opened.pageSize(index)[0]));
  }
  return out;
};

const inserted = wasm.open(doc.importPageAt(source, 1, 1, undefined), undefined);
expect(
  JSON.stringify(widths(inserted)) === JSON.stringify([100, 310, 110]),
  `importPageAt order: ${JSON.stringify(widths(inserted))}`,
);
const appended = wasm.open(doc.importPageAt(source, 2, 2, undefined), undefined);
expect(
  JSON.stringify(widths(appended)) === JSON.stringify([100, 110, 320]),
  `importPageAt append order: ${JSON.stringify(widths(appended))}`,
);

const imported = wasm.open(doc.importPages(source, [0, 2], undefined), undefined);
expect(
  JSON.stringify(widths(imported)) === JSON.stringify([100, 110, 300, 320]),
  `importPages order: ${JSON.stringify(widths(imported))}`,
);
const noteAnnotations = imported.annotations(2);
expect(
  noteAnnotations.length === 1 && noteAnnotations[0].contents === 'note',
  `importPages annotation: ${JSON.stringify(noteAnnotations)}`,
);

const merged = wasm.open(doc.mergeDocument(source, undefined), undefined);
expect(
  JSON.stringify(widths(merged)) === JSON.stringify([100, 110, 300, 310, 320]),
  `mergeDocument order: ${JSON.stringify(widths(merged))}`,
);

refuses(() => doc.importPageAt(source, 0, 9, undefined), 'importPageAt refuses a bad position');
refuses(() => doc.importPageAt(source, 9, 0, undefined), 'importPageAt refuses a bad page');
refuses(() => doc.importPages(source, [0, 0], undefined), 'importPages refuses a repeated page');
refuses(() => doc.importPages(source, [0, 9], undefined), 'importPages refuses an out-of-range page');
refuses(() => doc.importPages(source, 'nope', undefined), 'importPages refuses a non-array');
refuses(() => doc.importPages(source, [1.5], undefined), 'importPages refuses a fractional page');

const extracted = wasm.open(doc.extractPages([1, 0]), undefined);
expect(
  JSON.stringify(widths(extracted)) === JSON.stringify([110, 100]),
  `extractPages order: ${JSON.stringify(widths(extracted))}`,
);
refuses(() => doc.extractPages([]), 'extractPages refuses an empty selection');
refuses(() => doc.extractPages([9]), 'extractPages refuses an out-of-range page');
refuses(() => doc.extractPages('nope'), 'extractPages refuses a non-array');

const builder = new wasm.PdfBuilder();
builder.addPage(50, 50, undefined);
builder.importPage(source, 2, undefined);
builder.importPages(source, [0, 1], undefined);
expect(builder.pageCount() === 4, 'PdfBuilder imports append pages');
const built = wasm.open(builder.save(), undefined);
expect(
  JSON.stringify(widths(built)) === JSON.stringify([50, 320, 300, 310]),
  `PdfBuilder import order: ${JSON.stringify(widths(built))}`,
);

const refused = new wasm.PdfBuilder();
refused.addPage(50, 50, undefined);
refuses(() => refused.importPage(source, 9, undefined), 'PdfBuilder refuses a bad page');
refuses(() => refused.importPages(source, [0, 0], undefined), 'PdfBuilder refuses a repeat');
refuses(() => refused.importPages(source, [0, 9], undefined), 'PdfBuilder refuses an out-of-range page');
refuses(() => refused.importPages(source, 'nope', undefined), 'PdfBuilder refuses a non-array');
expect(refused.pageCount() === 1, 'PdfBuilder refusals leave the builder unchanged');

const plain = sizedPage(200, 'BT /F1 12 Tf 10 40 Td (open) Tj ET');
const plainImported = wasm.open(doc.importPageAt(plain, 0, 0, undefined), undefined);
expect(widths(plainImported)[0] === 200, 'importPageAt copies a plain source page');
