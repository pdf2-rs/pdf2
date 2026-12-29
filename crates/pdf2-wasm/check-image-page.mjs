// Node-side checks for image pages authored by PdfBuilder.addImagePage and
// PdfDocument.addImagePage. Imported by check.mjs at the end of the smoke run.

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
function rgba(pixels, width, x, y) {
  const index = (y * width + x) * 4;
  return [pixels[index], pixels[index + 1], pixels[index + 2], pixels[index + 3]];
}
function same(got, want) {
  return got.every((value, index) => value === want[index]);
}

const rgb = new Uint8Array([
  255, 0, 0, 0, 255, 0, // top row: red, green
  0, 0, 255, 255, 255, 255, // bottom row: blue, white
]);
const builder = new wasm.PdfBuilder();
builder.addImagePage('rgb', 2, 2, rgb, 100, 100, [20, 20, 80, 80]);
const built = wasm.open(builder.save(), undefined);
expect(built.pageCount() === 1, 'addImagePage appends one page');
const size = built.pageSize(0);
expect(
  Math.round(size[0]) === 100 && Math.round(size[1]) === 100,
  `addImagePage page size: ${JSON.stringify(size)}`,
);
const inventory = built.pageImages(0);
expect(
  inventory.length === 1 &&
    inventory[0].width === 2 &&
    inventory[0].height === 2 &&
    inventory[0].bitsPerComponent === 8 &&
    inventory[0].colorSpace === 'DeviceRGB' &&
    JSON.stringify(inventory[0].filters) === '["FlateDecode"]' &&
    inventory[0].name === 'Im0',
  `addImagePage RGB image dictionary: ${JSON.stringify(inventory)}`,
);
const pixels = built.renderPage(0, 1);
expect(
  pixels instanceof Uint8ClampedArray && pixels.length === 100 * 100 * 4,
  `addImagePage RGB render size: ${pixels?.length}`,
);
expect(
  same(rgba(pixels, 100, 5, 5), [255, 255, 255, 255]),
  'RGB image leaves the area outside its placement white',
);
expect(
  same(rgba(pixels, 100, 35, 35), [255, 0, 0, 255]),
  `RGB top-left red: ${rgba(pixels, 100, 35, 35)}`,
);
expect(
  same(rgba(pixels, 100, 65, 35), [0, 255, 0, 255]),
  `RGB top-right green: ${rgba(pixels, 100, 65, 35)}`,
);
expect(
  same(rgba(pixels, 100, 35, 65), [0, 0, 255, 255]),
  `RGB bottom-left blue: ${rgba(pixels, 100, 35, 65)}`,
);

const grayBuilder = new wasm.PdfBuilder();
const gray = new Uint8Array([0, 255, 255, 0]);
grayBuilder.addImagePage('gray', 2, 2, gray, 40, 40);
const grayDoc = wasm.open(grayBuilder.save(), undefined);
const grayInventory = grayDoc.pageImages(0);
expect(
  grayInventory.length === 1 &&
    grayInventory[0].colorSpace === 'DeviceGray' &&
    JSON.stringify(grayInventory[0].filters) === '["FlateDecode"]',
  `addImagePage gray dictionary: ${JSON.stringify(grayInventory)}`,
);
const grayPixels = grayDoc.renderPage(0, 1);
expect(
  same(rgba(grayPixels, 40, 10, 10), [0, 0, 0, 255]) &&
    same(rgba(grayPixels, 40, 30, 30), [0, 0, 0, 255]),
  'gray image draws dark samples',
);
expect(
  same(rgba(grayPixels, 40, 30, 10), [255, 255, 255, 255]),
  'gray image draws light samples',
);

const jpeg = new Uint8Array([
  0xff, 0xd8, 0xff, 0xc0, 0x00, 0x11, 0x08, 0x00, 0x01, 0x00, 0x01, 0x03, 0x01,
  0x11, 0x00, 0x02, 0x11, 0x00, 0x03, 0x11, 0x00, 0xff, 0xd9,
]);
const jpegBuilder = new wasm.PdfBuilder();
jpegBuilder.addImagePage('jpeg', 1, 1, jpeg, 50, 50);
const jpegDoc = wasm.open(jpegBuilder.save(), undefined);
const jpegInventory = jpegDoc.pageImages(0);
expect(
  jpegInventory.length === 1 &&
    jpegInventory[0].width === 1 &&
    jpegInventory[0].height === 1 &&
    jpegInventory[0].colorSpace === 'DeviceRGB' &&
    JSON.stringify(jpegInventory[0].filters) === '["DCTDecode"]',
  `addImagePage JPEG dictionary: ${JSON.stringify(jpegInventory)}`,
);

const before = builder.pageCount();
for (const [label, action] of [
  ['unknown format', () => builder.addImagePage('cmyk', 2, 2, rgb, 100, 100)],
  ['zero width', () => builder.addImagePage('rgb', 0, 2, rgb, 100, 100)],
  ['fractional height', () => builder.addImagePage('rgb', 2, 1.5, rgb, 100, 100)],
  ['short RGB data', () => builder.addImagePage('rgb', 2, 2, rgb.subarray(0, 11), 100, 100)],
  ['short gray data', () => builder.addImagePage('gray', 2, 2, rgb.subarray(0, 3), 100, 100)],
  ['empty JPEG data', () => builder.addImagePage('jpeg', 1, 1, new Uint8Array(0), 100, 100)],
  ['non-bytes data', () => builder.addImagePage('rgb', 2, 2, 'not bytes', 100, 100)],
  ['bad placement', () => builder.addImagePage('rgb', 2, 2, rgb, 100, 100, [1, 2, 3])],
  ['zero page width', () => builder.addImagePage('rgb', 2, 2, rgb, 0, 100)],
]) {
  refuses(action, `PdfBuilder.addImagePage refuses ${label}`);
}
expect(builder.pageCount() === before, 'PdfBuilder refusals leave the page count unchanged');
expect(wasm.open(builder.save(), undefined).pageCount() === 1, 'PdfBuilder refusals leave the builder intact');

const opened = wasm.open(readFileSync(join(fixtures, 'text.pdf')), undefined);
const edited = wasm.open(opened.addImagePage('rgb', 2, 2, rgb, 200, 200), undefined);
expect(edited.pageCount() === 2, 'addImagePage appends a page to an opened document');
expect(edited.text(0).includes('Hello, PDF 2.0'), 'addImagePage preserves the original page');
const openedSize = edited.pageSize(1);
expect(
  Math.round(openedSize[0]) === 200 && Math.round(openedSize[1]) === 200,
  `opened addImagePage page size: ${JSON.stringify(openedSize)}`,
);
const openedImages = edited.pageImages(1);
expect(
  openedImages.length === 1 &&
    openedImages[0].width === 2 &&
    openedImages[0].colorSpace === 'DeviceRGB',
  `opened addImagePage image: ${JSON.stringify(openedImages)}`,
);
const openedPixels = edited.renderPage(1, 1);
expect(
  same(rgba(openedPixels, 200, 50, 50), [255, 0, 0, 255]) &&
    same(rgba(openedPixels, 200, 150, 150), [255, 255, 255, 255]),
  'opened addImagePage renders its placement',
);
refuses(
  () => opened.addImagePage('rgb', 2, 2, rgb.subarray(0, 11), 200, 200),
  'opened addImagePage refuses a short RGB body',
);
refuses(
  () => opened.addImagePage('jpeg', 1, 1, new Uint8Array(0), 200, 200),
  'opened addImagePage refuses empty JPEG data',
);
expect(opened.pageCount() === 1, 'opened addImagePage refusals leave the receiver unchanged');

console.log('image page checks passed');
