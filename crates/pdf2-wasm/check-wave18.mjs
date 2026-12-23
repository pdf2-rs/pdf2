// Node-side tests for wave 18: path annotations, page import, catalog version
// authoring and annotation geometry reads.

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
function pagePdf(extra = '') {
  const content = '0 1 0 rg 0 0 100 100 re f\n';
  return simplePdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R${extra} >>`,
    `<< /Length ${content.length} >>\nstream\n${content}endstream`,
  ]);
}

const doc = wasm.open(pagePdf(), undefined);
const content = '0 0 1 rg 10 10 40 40 re f\n';
const imported = wasm.open(
  doc.importPage(
    simplePdf([
      '<< /Type /Catalog /Pages 2 0 R >>',
      '<< /Type /Pages /Kids [3 0 R] /Count 1 /MediaBox [0 0 300 200] >>',
      '<< /Type /Page /Parent 2 0 R /Contents 4 0 R /Annots [5 0 R] >>',
      `<< /Length ${content.length} >>\nstream\n${content}endstream`,
      '<< /Type /Annot /Subtype /Text /Rect [10 10 40 40] /Contents (note) >>',
    ]),
    0,
    undefined,
  ),
  undefined,
);
expect(imported.pageCount() === 2, 'importPage appends a page');
expect(imported.pageSize(1)[0] === 300, 'importPage materialises inherited box');

const polygon = wasm.open(
  doc.addPolygonAnnotation(
    0,
    [[20, 20], [80, 20], [80, 80], [20, 80]],
    [0, 0, 1],
    [1, 0, 0],
    1,
  ),
  undefined,
);
const polygonGeometry = polygon.annotationGeometry(0);
expect(polygonGeometry.length === 1 && polygonGeometry[0].subtype === 'Polygon', 'polygon subtype');
expect(polygonGeometry[0].vertices.length === 4, 'polygon vertices');

const ink = wasm.open(
  doc.addInkAnnotation(0, [[[10, 10], [50, 50]]], [1, 0, 0], 2),
  undefined,
);
const inkGeometry = ink.annotationGeometry(0);
expect(inkGeometry[0].subtype === 'Ink' && inkGeometry[0].inkPaths.length === 1, 'ink paths');
refuses(
  () => doc.addInkAnnotation(0, [[[1, 1]]], [1, 0, 0], 2),
  'addInkAnnotation refuses a one-point stroke',
);
refuses(
  () => doc.addPolygonAnnotation(0, [[1, 1], [2, 2]], [0, 0, 1], null, 1),
  'addPolygonAnnotation refuses too few vertices',
);

const versioned = wasm.open(doc.setCatalogVersion('1.7'), undefined);
expect(versioned.documentCatalogVersion() === '1.7', 'setCatalogVersion round-trip');
const cleared = wasm.open(versioned.clearCatalogVersion(), undefined);
expect((cleared.documentCatalogVersion() ?? null) === null, 'clearCatalogVersion removes the entry');
refuses(() => doc.setCatalogVersion('3.0'), 'setCatalogVersion refuses an unsupported version');
