// Node-side API checks for optional-content layers. Imported by check.mjs after
// pkg-node has been prepared, like check-editing.mjs.

import { createRequire } from 'node:module';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const fixtures = join(here, '..', '..', 'tests', 'fixtures');
const require = createRequire(import.meta.url);
const wasm = require(join(here, 'pkg-node', 'pdf2_wasm.js'));

function expect(condition, message) {
  if (!condition) {
    throw new Error(message);
  }
}

function refuses(action, pattern, message) {
  let failure = null;
  try {
    action();
  } catch (error) {
    failure = error;
  }
  expect(failure !== null, message);
  const text = String(failure?.message ?? failure);
  expect(pattern.test(text), `${message}: unexpected error ${text}`);
}

function pixel(pixels, width, x, y) {
  const offset = (y * width + x) * 4;
  return Array.from(pixels.slice(offset, offset + 4));
}

const doc = wasm.open(readFileSync(join(fixtures, 'optional-content.pdf')), undefined);
const layers = doc.layers();
expect(Array.isArray(layers) && layers.length === 2, `layers lists two groups: ${layers?.length}`);
expect(
  layers[0].id === '5 0' &&
    layers[0].objectNumber === 5 &&
    layers[0].name === 'Visible Layer' &&
    JSON.stringify(layers[0].intent) === '["View"]' &&
    layers[0].visibleByDefault === true,
  `first layer fields: ${JSON.stringify(layers[0])}`,
);
expect(
  layers[1].id === '6 0' &&
    layers[1].objectNumber === 6 &&
    layers[1].name === 'Hidden Layer' &&
    JSON.stringify(layers[1].intent) === '["View","Design"]' &&
    layers[1].visibleByDefault === false,
  `second layer fields: ${JSON.stringify(layers[1])}`,
);
const configuration = doc.layerConfiguration();
expect(
  configuration !== null &&
    configuration.baseState === 'ON' &&
    JSON.stringify(configuration.on) === '["5 0"]' &&
    JSON.stringify(configuration.off) === '["6 0"]',
  `layerConfiguration fields: ${JSON.stringify(configuration)}`,
);
const plain = wasm.open(readFileSync(join(fixtures, 'text.pdf')), undefined);
expect(plain.layers().length === 0 && plain.layerConfiguration() === null, 'text.pdf has no layers');
expect(typeof doc.renderPageWithLayers === 'function', 'renderPageWithLayers is exported');
expect(
  typeof doc.renderPageToCanvasWithLayers === 'function',
  'renderPageToCanvasWithLayers is exported',
);

const defaultPixels = doc.renderPage(0, 1.0);
expect(defaultPixels.length === 200 * 200 * 4, 'renderPage raster size');
const white = [255, 255, 255, 255];
const red = [255, 0, 0, 255];
const green = [0, 255, 0, 255];
const blue = [0, 0, 255, 255];
const yellow = [255, 255, 0, 255];
const probe = (pixels) => [
  pixel(pixels, 200, 50, 150),
  pixel(pixels, 200, 130, 150),
  pixel(pixels, 200, 50, 60),
  pixel(pixels, 200, 130, 60),
];
const same = (a, b) =>
  a.length === b.length &&
  a.every((value, index) =>
    Array.isArray(value) ? same(value, b[index]) : value === b[index],
  );
expect(
  same(probe(defaultPixels), [red, white, green, white]),
  `default configuration paints only the visible layer: ${JSON.stringify(probe(defaultPixels))}`,
);
for (const [label, overrides] of [
  ['null', null],
  ['undefined', undefined],
  ['empty array', []],
]) {
  const rendered = doc.renderPageWithLayers(0, 1.0, overrides);
  expect(
    rendered instanceof Uint8ClampedArray &&
      rendered.byteLength === defaultPixels.byteLength &&
      Buffer.compare(Buffer.from(rendered), Buffer.from(defaultPixels)) === 0,
    `renderPageWithLayers(${label}) matches renderPage byte for byte`,
  );
}

const showHidden = doc.renderPageWithLayers(0, 1.0, [{ name: 'Hidden Layer', visible: true }]);
expect(
  same(probe(showHidden), [red, blue, green, yellow]),
  `override by name shows the hidden layer: ${JSON.stringify(probe(showHidden))}`,
);
const showHiddenById = doc.renderPageWithLayers(0, 1.0, [{ id: '6 0', visible: true }]);
const showHiddenByNumber = doc.renderPageWithLayers(0, 1.0, [{ id: 6, visible: true }]);
expect(
  same(showHiddenById, showHidden) && same(showHiddenByNumber, showHidden),
  'overrides by id string and object number match the override by name',
);

const hideVisible = doc.renderPageWithLayers(0, 1.0, [{ name: 'Visible Layer', visible: false }]);
expect(
  same(probe(hideVisible), [white, white, white, white]),
  `override by name hides the visible layer: ${JSON.stringify(probe(hideVisible))}`,
);
const swapped = doc.renderPageWithLayers(0, 1.0, [
  { name: 'Visible Layer', visible: false },
  { name: 'Hidden Layer', visible: true },
]);
expect(
  same(probe(swapped), [white, blue, white, yellow]),
  `two rules select the hidden layer only: ${JSON.stringify(probe(swapped))}`,
);
const lastWins = doc.renderPageWithLayers(0, 1.0, [
  { name: 'Hidden Layer', visible: true },
  { id: '6 0', visible: false },
]);
expect(
  same(probe(lastWins), [red, white, green, white]),
  'a later rule for the same group wins',
);
const unchanged = doc.renderPage(0, 1.0);
expect(
  same(unchanged, defaultPixels),
  'a refused call or an overridden render leaves the document default render unchanged',
);

refuses(
  () => doc.renderPageWithLayers(0, 1.0, 'nope'),
  /overrides must be an array/,
  'a non-array override is refused',
);
refuses(
  () => doc.renderPageWithLayers(0, 1.0, {}),
  /overrides must be an array/,
  'an object override is refused',
);
refuses(
  () => doc.renderPageWithLayers(0, 1.0, [null]),
  /override rule 0 must be an object/,
  'a null rule is refused',
);
const tooManyRules = Array.from({ length: 4097 }, () => ({
  name: 'Visible Layer',
  visible: true,
}));
refuses(
  () => doc.renderPageWithLayers(0, 1.0, tooManyRules),
  /too many entries \(4097, limit 4096\)/,
  'layer override arrays are capped at 4096 entries',
);
refuses(
  () => doc.renderPageWithLayers(0, 1.0, [{ name: 'Visible Layer' }]),
  /boolean `visible`/,
  'a rule without visible is refused',
);
refuses(
  () => doc.renderPageWithLayers(0, 1.0, [{ name: 'Visible Layer', visible: 1 }]),
  /boolean `visible`/,
  'a non-boolean visible is refused',
);
refuses(
  () => doc.renderPageWithLayers(0, 1.0, [{ visible: true }]),
  /exactly one of `name`/,
  'a rule without name or id is refused',
);
refuses(
  () => doc.renderPageWithLayers(0, 1.0, [{ name: 'Visible Layer', id: 5, visible: true }]),
  /exactly one of `name`/,
  'a rule with both name and id is refused',
);
refuses(
  () => doc.renderPageWithLayers(0, 1.0, [{ name: 5, visible: true }]),
  /`name` must be a string/,
  'a non-string name is refused',
);
refuses(
  () => doc.renderPageWithLayers(0, 1.0, [{ name: 'Missing Layer', visible: true }]),
  /unknown layer name "Missing Layer"/,
  'an unknown layer name is refused',
);
refuses(
  () => doc.renderPageWithLayers(0, 1.0, [{ id: '99 0', visible: true }]),
  /unknown layer id "99 0"/,
  'an unknown object id string is refused',
);
refuses(
  () => doc.renderPageWithLayers(0, 1.0, [{ id: 99, visible: true }]),
  /unknown layer id "99"/,
  'an unknown object number is refused',
);
refuses(
  () => doc.renderPageWithLayers(0, 1.0, [{ id: '5 1', visible: true }]),
  /unknown layer id "5 1"/,
  'an object id with the wrong generation is refused',
);
refuses(
  () => doc.renderPageWithLayers(0, 1.0, [{ id: 'x', visible: true }]),
  /override `id`/,
  'a malformed object id string is refused',
);
refuses(
  () => doc.renderPageWithLayers(0, 1.0, [{ id: 1.5, visible: true }]),
  /non-negative integer object number/,
  'a non-integer object number is refused',
);
refuses(
  () => doc.renderPageWithLayers(0, 1.0, [{ id: -5, visible: true }]),
  /non-negative integer object number/,
  'a negative object number is refused',
);
refuses(
  () => doc.renderPageWithLayers(1, 1.0, []),
  /page index 1 is out of range/,
  'a page past the end is refused',
);
refuses(
  () => doc.renderPageWithLayers(0, 0, []),
  /scale must be a positive finite number/,
  'a zero scale is refused',
);
refuses(
  () => doc.renderPageWithLayers(0, -1, []),
  /scale must be a positive finite number/,
  'a negative scale is refused',
);
refuses(
  () => doc.renderPageWithLayers(0, Number.NaN, []),
  /scale must be a positive finite number/,
  'a NaN scale is refused',
);
refuses(
  () => doc.renderPageWithLayers(0, Number.POSITIVE_INFINITY, []),
  /scale must be a positive finite number/,
  'an infinite scale is refused',
);
refuses(
  () => doc.renderPageWithLayers(0, 1.0, [{ name: 'Missing Layer', visible: true }]),
  /unknown layer name/,
  'the same unknown layer is still refused after valid overrides',
);
expect(
  same(doc.renderPageWithLayers(0, 1.0, [{ name: 'Hidden Layer', visible: true }]), showHidden),
  'refused calls leave the document usable and unchanged',
);
const plainPixels = plain.renderPageWithLayers(0, 1.0, []);
expect(plainPixels instanceof Uint8ClampedArray, 'plain documents still render with an empty rule list');
refuses(
  () => plain.renderPageWithLayers(0, 1.0, [{ name: 'Layer', visible: true }]),
  /unknown layer name/,
  'overrides on a document without layers are refused',
);
