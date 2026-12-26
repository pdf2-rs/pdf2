// Focused smoke test for opt-in bicubic image magnification.
// Run after wasm-bindgen has produced pkg-node, or via `cargo xtask wasm-package`.

import { mkdirSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const pkgNode = join(here, 'pkg-node');
mkdirSync(pkgNode, { recursive: true });
writeFileSync(
  join(pkgNode, 'package.json'),
  JSON.stringify({ type: 'commonjs' }),
);
const require = createRequire(import.meta.url);
const wasm = require(join(pkgNode, 'pdf2_wasm.js'));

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

function expect(condition, message) {
  if (!condition) {
    throw new Error(message);
  }
}

// A 4×1 gray step magnified over a 40×40 page: at device x=17 the source
// fraction is 1/4, where bilinear gives 32 and Catmull-Rom gives 26 for a
// 0,0,127,127 step. The separate opt-in entry point must not alter renderPage.
const imageStep = String.fromCharCode(0, 0, 127, 127);
const imagePdf = (interpolate) => simplePdf([
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 40] /Contents 4 0 R /Resources << /XObject << /Im1 5 0 R >> >> >>',
  `<< /Length 28 >>\nstream\nq 40 0 0 40 0 0 cm /Im1 Do Q\nendstream`,
  `<< /Type /XObject /Subtype /Image /Width 4 /Height 1 /ColorSpace /DeviceGray /BitsPerComponent 8 /Interpolate ${interpolate} /Length 4 >>\nstream\n${imageStep}\nendstream`,
]);
const interpolated = wasm.open(imagePdf('true'), undefined);
const imageBilinear = interpolated.renderPage(0, 1.0);
const imageBicubic = interpolated.renderPageBicubic(0, 1.0);
const stepOffset = (5 * 40 + 17) * 4;
expect(imageBilinear[stepOffset] === 32, 'renderPage keeps bilinear image sampling');
expect(imageBicubic[stepOffset] === 26, 'renderPageBicubic applies the Catmull-Rom kernel');
const nearest = wasm.open(imagePdf('false'), undefined);
const nearestDefault = nearest.renderPage(0, 1.0);
const nearestBicubic = nearest.renderPageBicubic(0, 1.0);
expect(
  nearestDefault.every((value, index) => value === nearestBicubic[index]),
  'renderPageBicubic keeps uncached /Interpolate false nearest',
);

console.log('bicubic checks passed');
