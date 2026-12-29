// Structured page image/font inventory checks, split out of check.mjs to keep
// that legacy file within its file-length allowance.

import { readFileSync } from 'node:fs';
import { deflateSync } from 'node:zlib';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const fixtures = join(here, '..', '..', 'tests', 'fixtures');
const require = createRequire(import.meta.url);
const wasm = require(join(here, 'pkg-node', 'pdf2_wasm.js'));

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

const text = wasm.open(readFileSync(join(fixtures, 'text.pdf')), undefined);
const inventoryContent = 'q /Im1 Do Q\nBI /W 2 /H 2 /BPC 8 /CS /RGB /F /Fl ID abcdef EI\n';
const inventoryDoc = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Resources << /XObject << /Im1 5 0 R >> /Font << /F1 6 0 R >> >> >>',
    `<< /Length ${inventoryContent.length} >>\nstream\n${inventoryContent}\nendstream`,
    '<< /Type /XObject /Subtype /Image /Width 4 /Height 3 /BitsPerComponent 8 /ColorSpace /DeviceRGB /Filter /FlateDecode /Interpolate true /Length 3 >>\nstream\nimg\nendstream',
    '<< /Type /Font /Subtype /TrueType /BaseFont /Helvetica /Encoding << /BaseEncoding /WinAnsiEncoding /Differences [65 /A /B] >> /ToUnicode 8 0 R /FirstChar 65 /LastChar 66 /Widths [600 600] /FontDescriptor 7 0 R >>',
    '<< /Type /FontDescriptor /FontName /Helvetica /MissingWidth 500 /FontFile2 9 0 R >>',
    '<< /Length 0 >>\nstream\n\nendstream',
    '<< /Length 4 >>\nstream\nttf!\nendstream',
  ]),
  undefined,
);
const inventoryImages = inventoryDoc.pageImages(0);
expect(
  Array.isArray(inventoryImages) && inventoryImages.length === 2,
  `pageImages length: ${inventoryImages?.length}`,
);
expect(
  inventoryImages[0].name === 'Im1' &&
    inventoryImages[0].object === '5 0' &&
    inventoryImages[0].inline === false &&
    inventoryImages[0].width === 4 &&
    inventoryImages[0].height === 3 &&
    inventoryImages[0].bitsPerComponent === 8 &&
    inventoryImages[0].colorSpace === 'DeviceRGB' &&
    JSON.stringify(inventoryImages[0].filters) === '["FlateDecode"]' &&
    inventoryImages[0].mask === null &&
    inventoryImages[0].predictor === null &&
    inventoryImages[0].interpolate === true,
  `image fields: ${JSON.stringify(inventoryImages[0])}`,
);
expect(
  inventoryImages[1].name === null &&
    inventoryImages[1].object === null &&
    inventoryImages[1].inline === true &&
    inventoryImages[1].colorSpace === 'DeviceRGB' &&
    JSON.stringify(inventoryImages[1].filters) === '["FlateDecode"]',
  `inline image fields: ${JSON.stringify(inventoryImages[1])}`,
);
const inventoryFonts = inventoryDoc.pageFonts(0);
expect(
  Array.isArray(inventoryFonts) && inventoryFonts.length === 1,
  `pageFonts length: ${inventoryFonts?.length}`,
);
expect(
  inventoryFonts[0].name === 'F1' &&
    inventoryFonts[0].object === '6 0' &&
    inventoryFonts[0].subtype === 'TrueType' &&
    inventoryFonts[0].baseFont === 'Helvetica' &&
    inventoryFonts[0].encoding === 'WinAnsiEncoding (3 differences)' &&
    inventoryFonts[0].embedded === 'TrueType' &&
    inventoryFonts[0].toUnicode === true &&
    inventoryFonts[0].widths === 2 &&
    inventoryFonts[0].defaultWidth === 500 &&
    inventoryFonts[0].firstChar === 65 &&
    inventoryFonts[0].lastChar === 66 &&
    Array.isArray(inventoryFonts[0].descendants) &&
    inventoryFonts[0].descendants.length === 0,
  `font fields: ${JSON.stringify(inventoryFonts[0])}`,
);
const pageInventory = inventoryDoc.pageInventory(0);
expect(
  Array.isArray(pageInventory.images) &&
    Array.isArray(pageInventory.fonts) &&
    pageInventory.images.length === 2 &&
    pageInventory.fonts.length === 1,
  `pageInventory shape: ${JSON.stringify(pageInventory)}`,
);
expect(text.pageImages(0).length === 0, 'text.pdf has no page images');
expect(
  text.pageFonts(0).length === 2 &&
    text.pageFonts(0).map((font) => font.name).join(',') === 'F1,F2',
  'text.pdf lists its two page fonts',
);
const inventoryProgram = inventoryDoc.pageFontProgram(0, 'F1');
expect(
  inventoryProgram instanceof Uint8Array &&
    inventoryProgram.length === 4 &&
    new TextDecoder().decode(inventoryProgram) === 'ttf!',
  `pageFontProgram bytes: ${inventoryProgram}`,
);
expect(
  inventoryDoc.pageFontProgram(0, 'F2') === null,
  'pageFontProgram returns null for an unknown resource name',
);
const compositeFontDoc = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /Font << /F1 4 0 R >> >> >>',
    '<< /Type /Font /Subtype /Type0 /BaseFont /Fixture /Encoding /Identity-H /DescendantFonts [5 0 R] >>',
    '<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Fixture /FontDescriptor 6 0 R >>',
    '<< /Type /FontDescriptor /FontName /Fixture /FontFile3 7 0 R >>',
    '<< /Length 4 /Subtype /OpenType >>\nstream\notf!\nendstream',
  ]),
  undefined,
);
const compositeProgram = compositeFontDoc.pageFontProgram(0, 'F1');
expect(
  compositeProgram instanceof Uint8Array &&
    new TextDecoder().decode(compositeProgram) === 'otf!',
  `pageFontProgram composite descendant: ${compositeProgram}`,
);
let programLimitRefused = false;
compositeFontDoc.setDecodedLimit(2);
try {
  compositeFontDoc.pageFontProgram(0, 'F1');
} catch (error) {
  programLimitRefused = error instanceof Error && error.code === 'limit';
}
expect(programLimitRefused, 'pageFontProgram refuses an over-limit program');
const badProgramDoc = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /Font (name) >> >>',
  ]),
  undefined,
);
let programMalformedRefused = false;
try {
  badProgramDoc.pageFontProgram(0, 'F1');
} catch (error) {
  programMalformedRefused = error instanceof Error && error.code === 'malformed';
}
expect(programMalformedRefused, 'pageFontProgram refuses a malformed font resource');
const badInventory = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /XObject [1 2] >> >>',
  ]),
  undefined,
);
let inventoryRefused = false;
try {
  badInventory.pageImages(0);
} catch (error) {
  inventoryRefused = error instanceof Error && error.code === 'malformed';
}
expect(inventoryRefused, 'pageImages refuses a malformed resource dictionary');

function binaryPdf(objects) {
  const out = [];
  const offsets = [];
  let length = 0;
  const push = (chunk) => {
    const bytes = typeof chunk === 'string' ? Buffer.from(chunk, 'latin1') : Buffer.from(chunk);
    out.push(bytes);
    length += bytes.length;
  };
  push('%PDF-2.0\n');
  objects.forEach((body, index) => {
    offsets.push(length);
    push(`${index + 1} 0 obj\n`);
    push(body);
    push('\nendobj\n');
  });
  const xref = length;
  push(`xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`);
  for (const offset of offsets) {
    push(`${String(offset).padStart(10, '0')} 00000 n \n`);
  }
  push(`trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`);
  return new Uint8Array(Buffer.concat(out));
}

function streamBytes(dict, data) {
  const body = typeof data === 'string' ? Buffer.from(data, 'latin1') : Buffer.from(data);
  return Buffer.concat([
    Buffer.from(`<< /Length ${body.length} ${dict} >>\nstream\n`, 'latin1'),
    body,
    Buffer.from('\nendstream', 'latin1'),
  ]);
}

function errorCode(action) {
  try {
    action();
  } catch (error) {
    return error?.code;
  }
  return null;
}

const jpeg = Buffer.from([0xff, 0xd8, 0xff, 0xe0, 1, 2, 3, 4, 0xff, 0xd9]);
const pixelFlate = deflateSync(Buffer.from([42]));
const dataContent = Buffer.concat([
  Buffer.from('q /Im1 Do Q\nBI /W 1 /H 1 /BPC 8 /CS /G ID A EI\nBI /W 1 /H 1 /BPC 8 /CS /G /F /Fl ID ', 'latin1'),
  pixelFlate,
  Buffer.from(' EI\n', 'latin1'),
]);
const dataDoc = wasm.open(
  binaryPdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R /Resources << /XObject << /Im1 5 0 R >> >> >>',
    streamBytes('', dataContent),
    streamBytes(
      '/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 /ColorSpace /DeviceRGB /Filter [/FlateDecode /DCTDecode]',
      deflateSync(jpeg),
    ),
  ]),
  undefined,
);
expect(dataDoc.pageImages(0).length === 3, 'pageImageData fixture has three images');
const dctData = dataDoc.pageImageData(0, 0);
expect(
  dctData instanceof Uint8Array && Buffer.compare(Buffer.from(dctData), jpeg) === 0,
  `pageImageData unwraps Flate and keeps the JPEG encoded: ${Array.from(dctData).slice(0, 8)}`,
);
const inlineUnfiltered = dataDoc.pageImageData(0, 1);
expect(
  inlineUnfiltered instanceof Uint8Array && inlineUnfiltered.length === 1 && inlineUnfiltered[0] === 65,
  `pageImageData returns inline unfiltered pixels: ${Array.from(inlineUnfiltered)}`,
);
const inlineFlate = dataDoc.pageImageData(0, 2);
expect(
  inlineFlate instanceof Uint8Array && inlineFlate.length === 1 && inlineFlate[0] === 42,
  `pageImageData decodes inline Flate pixels: ${Array.from(inlineFlate)}`,
);
expect(
  errorCode(() => dataDoc.pageImageData(0, 3)) === 'malformed',
  'pageImageData refuses an out-of-range image index',
);
expect(
  errorCode(() => dataDoc.pageImageData(1, 0)) === 'malformed',
  'pageImageData refuses an out-of-range page index',
);

const badDataContent = Buffer.concat([
  Buffer.from('BI /W 1 /H 1 /BPC 8 /CS /G /F /Fl ID ', 'latin1'),
  Buffer.from([0xff, 0xff]),
  Buffer.from(' EI\n', 'latin1'),
]);
const badDataDoc = wasm.open(
  binaryPdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>',
    streamBytes('', badDataContent),
  ]),
  undefined,
);
expect(
  errorCode(() => badDataDoc.pageImageData(0, 0)) === 'malformed',
  'pageImageData throws a structured error on a bad Flate payload',
);
