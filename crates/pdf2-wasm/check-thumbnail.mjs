// Node-side tests for page /Thumb thumbnail readers, extraction and RGB
// authoring. Imported by check.mjs after pkg-node has been prepared.

import { deflateSync } from 'node:zlib';
import { createRequire } from 'node:module';
import { dirname, join as pathJoin } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const require = createRequire(import.meta.url);
const wasm = require(pathJoin(here, 'pkg-node', 'pdf2_wasm.js'));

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

const encoder = new TextEncoder();

function join(...parts) {
  const length = parts.reduce((total, part) => total + part.length, 0);
  const output = new Uint8Array(length);
  let at = 0;
  for (const part of parts) {
    output.set(part, at);
    at += part.length;
  }
  return output;
}

function stream(dict, data) {
  const bytes = typeof data === 'string' ? encoder.encode(data) : data;
  return join(
    encoder.encode(`<< /Length ${bytes.length} ${dict} >>\nstream\n`),
    bytes,
    encoder.encode('\nendstream'),
  );
}

function pdf(objects) {
  const chunks = [encoder.encode('%PDF-2.0\n')];
  let offset = chunks[0].length;
  const offsets = [];
  const push = (bytes) => {
    chunks.push(bytes);
    offset += bytes.length;
  };
  objects.forEach((body, index) => {
    offsets.push(offset);
    push(encoder.encode(`${index + 1} 0 obj\n`));
    push(typeof body === 'string' ? encoder.encode(body) : body);
    push(encoder.encode('\nendobj\n'));
  });
  const xref = offset;
  push(encoder.encode(`xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`));
  for (const at of offsets) {
    push(encoder.encode(`${String(at).padStart(10, '0')} 00000 n \n`));
  }
  push(
    encoder.encode(
      `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`,
    ),
  );
  return join(...chunks);
}

function pagePdf(pageEntry, thumb) {
  const objects = [
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] ${pageEntry} >>`,
  ];
  if (thumb) objects.push(thumb);
  return pdf(objects);
}

function sameBytes(actual, expected, message) {
  expect(actual instanceof Uint8Array, `${message}: a Uint8Array`);
  expect(
    actual.length === expected.length && actual.every((value, index) => value === expected[index]),
    `${message}: ${Array.from(actual)} != ${Array.from(expected)}`,
  );
}

const rgb = new Uint8Array([
  255, 0, 0, 0, 255, 0,
  0, 0, 255, 255, 255, 255,
]);

// Read a Flate-compressed /DeviceRGB thumbnail.
const flate = wasm.open(
  pagePdf(
    '/Thumb 4 0 R',
    stream(
      '/Type /XObject /Subtype /Image /Width 2 /Height 2 /BitsPerComponent 8 /ColorSpace /DeviceRGB /Filter /FlateDecode',
      new Uint8Array(deflateSync(rgb)),
    ),
  ),
  undefined,
);
const flateMeta = flate.pageThumbnail(0);
expect(
  flateMeta &&
    flateMeta.width === 2 &&
    flateMeta.height === 2 &&
    flateMeta.bitsPerComponent === 8 &&
    flateMeta.colorSpace === 'DeviceRGB' &&
    flateMeta.filters.length === 1 &&
    flateMeta.filters[0] === 'FlateDecode' &&
    flateMeta.bytes === rgb.length,
  `Flate thumbnail metadata: ${JSON.stringify(flateMeta)}`,
);
sameBytes(flate.pageThumbnailData(0), rgb, 'Flate thumbnail pixels');

// A DCT thumbnail keeps its terminal JPEG payload.
const jpeg = new Uint8Array([0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, 0xff, 0xd9]);
const dct = wasm.open(
  pagePdf(
    '/Thumb 4 0 R',
    stream(
      '/Type /XObject /Subtype /Image /Width 4 /Height 3 /BitsPerComponent 8 /ColorSpace /DeviceRGB /Filter /DCTDecode',
      jpeg,
    ),
  ),
  undefined,
);
const dctMeta = dct.pageThumbnail(0);
expect(
  dctMeta &&
    dctMeta.width === 4 &&
    dctMeta.height === 3 &&
    dctMeta.filters.length === 1 &&
    dctMeta.filters[0] === 'DCTDecode',
  `DCT thumbnail metadata: ${JSON.stringify(dctMeta)}`,
);
sameBytes(dct.pageThumbnailData(0), jpeg, 'DCT thumbnail payload');

// Absence, authoring and clearing.
const absent = wasm.open(pagePdf('', undefined), undefined);
expect(absent.pageThumbnail(0) === null, 'a page without /Thumb returns null');
expect(absent.pageThumbnailData(0) === null, 'a page without /Thumb has no data');

const updated = wasm.open(absent.setPageThumbnail(0, 2, 2, rgb), undefined);
const updatedMeta = updated.pageThumbnail(0);
expect(
  updatedMeta &&
    updatedMeta.width === 2 &&
    updatedMeta.height === 2 &&
    updatedMeta.bitsPerComponent === 8 &&
    updatedMeta.colorSpace === 'DeviceRGB' &&
    updatedMeta.filters[0] === 'FlateDecode',
  `authored thumbnail metadata: ${JSON.stringify(updatedMeta)}`,
);
sameBytes(updated.pageThumbnailData(0), rgb, 'authored thumbnail pixels');
const cleared = wasm.open(updated.clearPageThumbnail(0), undefined);
expect(cleared.pageThumbnail(0) === null, 'clearPageThumbnail removes /Thumb');
expect(cleared.pageThumbnailData(0) === null, 'cleared page has no thumbnail data');

const builder = new wasm.PdfBuilder();
builder.addPage();
builder.setPageThumbnail(0, 2, 2, rgb);
const built = wasm.open(builder.save(), undefined);
sameBytes(built.pageThumbnailData(0), rgb, 'builder thumbnail pixels');
builder.clearPageThumbnail(0);
expect(
  wasm.open(builder.save(), undefined).pageThumbnail(0) === null,
  'PdfBuilder.clearPageThumbnail removes /Thumb',
);

// Refusals: bad dimensions, mismatched length and non-image streams.
refuses(() => absent.setPageThumbnail(0, 2, 2, rgb.slice(0, 11)), 'short RGB refused');
refuses(() => absent.setPageThumbnail(0, 0, 2, rgb), 'zero width refused');
refuses(
  () => absent.setPageThumbnail(0, 70000, 1, new Uint8Array(0)),
  'over-cap width refused',
);
refuses(() => builder.setPageThumbnail(0, 2, 2, rgb.slice(0, 11)), 'builder short RGB refused');
const nonImage = wasm.open(
  pagePdf('/Thumb 4 0 R', stream('/Type /XObject /Subtype /Form /BBox [0 0 1 1]', 'q Q')),
  undefined,
);
refuses(() => nonImage.pageThumbnail(0), 'non-image /Thumb stream refused');

console.log('page thumbnail checks passed');
