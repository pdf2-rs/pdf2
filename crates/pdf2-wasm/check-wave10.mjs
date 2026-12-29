// Node-side tests for viewer page-boundary preferences, annotation visual and
// identity properties, and page /LastModified and /UserUnit authoring.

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

const builder = new wasm.PdfBuilder();
builder.addPage();
builder.setViewerPreferences({
  hideToolbar: true,
  viewArea: 'MediaBox',
  viewClip: 'CropBox',
  printArea: 'TrimBox',
  printClip: 'ArtBox',
});
builder.setPageLastModified(0, 'D:20261222120000Z');
builder.setPageUserUnit(0, 2.5);
refuses(
  () => builder.setViewerPreferences({ viewArea: 'NoSuchBox' }),
  'setViewerPreferences refuses an unknown page boundary',
);
refuses(
  () => builder.setPageLastModified(0, 'not-a-date'),
  'setPageLastModified refuses a malformed date',
);
refuses(() => builder.setPageUserUnit(0, 0), 'setPageUserUnit refuses a non-positive unit');
const built = wasm.open(builder.save(), undefined);
const viewer = built.viewerPreferences();
expect(
  viewer &&
    viewer.hideToolbar === true &&
    viewer.viewArea === 'MediaBox' &&
    viewer.viewClip === 'CropBox' &&
    viewer.printArea === 'TrimBox' &&
    viewer.printClip === 'ArtBox',
  `viewer page-boundary preferences: ${JSON.stringify(viewer)}`,
);
expect(
  built.pageLastModified(0) === 'D:20261222120000Z',
  `page /LastModified: ${built.pageLastModified(0)}`,
);
expect(built.pageUserUnit(0) === 2.5, 'page /UserUnit');

const cleared = wasm.open(built.clearPageUserUnit(0), undefined);
expect(cleared.pageUserUnit(0) === 1, 'clearPageUserUnit restores the default');
const undated = wasm.open(built.setPageLastModified(0, null), undefined);
expect(undated.pageLastModified(0) == null, 'setPageLastModified(null) clears /LastModified');

// Annotation properties through the editing path.
const withAnnot = wasm.open(
  built.addSquareAnnotation(0, [10, 10, 80, 80], [1, 0, 0], null, 1),
  undefined,
);
expect(withAnnot.pageAnnotationCount(0) === 1, 'square annotation added');
let bytes = withAnnot.setAnnotationBlendMode(0, 0, 'Multiply');
bytes = wasm.open(bytes, undefined).setAnnotationInteriorColor(0, 0, [0.1, 0.2, 0.3]);
bytes = wasm.open(bytes, undefined).setAnnotationColor(0, 0, [0.2, 0.3, 0.4]);
bytes = wasm.open(bytes, undefined).setAnnotationBorderStyle(0, 0, 2, 'D', [3, 1]);
bytes = wasm.open(bytes, undefined).setAnnotationUniqueName(0, 0, 'note-7');
bytes = wasm.open(bytes, undefined).setAnnotationModificationDate(0, 0, 'D:20261222120000Z');
bytes = wasm.open(bytes, undefined).setAnnotationCreationDate(0, 0, 'D:20261221110000Z');
const styled = wasm.open(bytes, undefined);
const details = styled.pageAnnotationDetails(0);
expect(
  details.length === 1 &&
    details[0].uniqueName === 'note-7' &&
    details[0].borderWidth === 2 &&
    details[0].borderDashes.length === 2 &&
    details[0].borderDashes[0] === 3 &&
    details[0].colour.length === 3 &&
    Math.abs(details[0].colour[0] - 0.2) < 1e-9 &&
    Math.abs(details[0].colour[1] - 0.3) < 1e-9 &&
    Math.abs(details[0].colour[2] - 0.4) < 1e-9,
  `annotation details: ${JSON.stringify(details)}`,
);
refuses(
  () => styled.setAnnotationColor(0, 0, [1.5, 0, 0]),
  'setAnnotationColor refuses an out-of-range component',
);
refuses(
  () => styled.setAnnotationColor(0, 0, [0.1, 0.2]),
  'setAnnotationColor refuses a short colour',
);
refuses(
  () => styled.setAnnotationColor(0, 9, [0.1, 0.2, 0.3]),
  'setAnnotationColor refuses an out-of-range annotation index',
);
refuses(
  () => styled.setAnnotationInteriorColor(0, 0, [1.5, 0, 0]),
  'setAnnotationInteriorColor refuses an out-of-range component',
);
const date = styled.pageAnnotationDates(0);
expect(
  date.length === 1 && date[0] === 'D:20261222120000Z',
  `annotation modification date: ${JSON.stringify(date)}`,
);
const createdDates = styled.pageAnnotationCreationDates(0);
expect(
  createdDates.length === 1 && createdDates[0] === 'D:20261221110000Z',
  `annotation creation date: ${JSON.stringify(createdDates)}`,
);
refuses(
  () => styled.setAnnotationCreationDate(0, 0, 'nope'),
  'setAnnotationCreationDate refuses a malformed date',
);
const recreated = wasm.open(styled.setAnnotationCreationDate(0, 0, null), undefined);
expect(
  recreated.pageAnnotationCreationDates(0).length === 1 &&
    recreated.pageAnnotationCreationDates(0)[0] === '',
  'setAnnotationCreationDate(null) clears /CreationDate',
);
expect(
  recreated.pageAnnotationDates(0)[0] === 'D:20261222120000Z',
  'clearing /CreationDate leaves /M untouched',
);
refuses(
  () => styled.setAnnotationBlendMode(0, 0, 'Vivid'),
  'setAnnotationBlendMode refuses an unknown mode',
);
refuses(
  () => styled.setAnnotationModificationDate(0, 0, 'nope'),
  'setAnnotationModificationDate refuses a malformed date',
);
let oversizedDashesError = '';
try {
  styled.setAnnotationBorderStyle(0, 0, 2, 'D', new Array(2 ** 32 - 1));
} catch (error) {
  oversizedDashesError = String(error && error.message ? error.message : error);
}
expect(
  oversizedDashesError.includes('too many entries'),
  `setAnnotationBorderStyle refuses a sparse oversized dash array before allocating: ${oversizedDashesError}`,
);
const deselected = wasm.open(styled.setAnnotationBlendMode(0, 0, null), undefined);
expect(deselected.pageAnnotationCount(0) === 1, 'clearing a property keeps the annotation');
const deselectedInterior = wasm.open(styled.setAnnotationInteriorColor(0, 0, null), undefined);
expect(
  deselectedInterior.pageAnnotationCount(0) === 1,
  'clearing the interior colour keeps the annotation',
);
