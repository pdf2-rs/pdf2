// Node-side smoke tests for choice fills, form appearances, outlines and
// PDF 2.0 metadata authoring. Imported by check-editing.mjs.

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
  let out = '%PDF-2.0\n', offsets = [];
  objects.forEach((body, index) => { offsets.push(out.length); out += `${index + 1} 0 obj\n${body}\nendobj\n`; });
  const xref = out.length;
  out += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  for (const offset of offsets) out += `${String(offset).padStart(10, '0')} 00000 n \n`;
  out += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return new TextEncoder().encode(out);
}

const original = wasm.open(readFileSync(join(fixtures, 'text.pdf')), undefined);
const form = wasm.open(readFileSync(join(fixtures, 'forms-fill.pdf')), undefined);
const fieldValue = (document, name) => document.formFields().find((field) => field.name === name)?.value;
const agree = form.formFields().find((field) => field.name === 'Agree');
expect(
  JSON.stringify(agree?.states) === JSON.stringify(['Off', 'On']),
  `button fields expose their /AP /N states: ${JSON.stringify(agree?.states)}`,
);

// Choices and generated appearances.
const chosenBytes = form.setChoice('Choice', 'alpha');
expect(chosenBytes instanceof Uint8Array, 'setChoice returns updated PDF bytes');
const chosen = wasm.open(chosenBytes, undefined);
expect(fieldValue(chosen, 'Choice') === 'alpha', 'setChoice accepts a single option string');
const displayChosen = wasm.open(form.setChoice('Choice', ['Alpha display']), undefined);
expect(fieldValue(displayChosen, 'Choice') === 'alpha', 'setChoice accepts display strings');
const handoff = form.setChoice('Choice', 'alpha', true);
expect(new TextDecoder().decode(handoff).includes('/NeedAppearances true'), 'setChoice writes the appearance hand-off on request');
const multi = wasm.open(form.setFieldMultiSelect('Choice', true), undefined);
const multiChosen = wasm.open(multi.setChoice('Choice', ['alpha', 'Beta']), undefined);
expect(fieldValue(multiChosen, 'Choice') === 'alpha' && multiChosen.formFields().length === form.formFields().length, 'setChoice accepts an array for a multi-select field');
const multiField = multiChosen.formFields().find((field) => field.name === 'Choice');
expect(
  JSON.stringify(multiField?.values) === JSON.stringify(['alpha', 'Beta']),
  `formFields exposes every preselected choice value: ${JSON.stringify(multiField?.values)}`,
);
const regenerated = wasm.open(wasm.open(handoff, undefined).regenerateFormAppearances(), undefined);
expect(fieldValue(regenerated, 'Choice') === 'alpha' && regenerated.pageCount() === 1, 'regenerateFormAppearances keeps field values');
refuses(() => form.setChoice('Choice', ['alpha', 'Beta']), 'a multi-selection on a single-select field is refused');
refuses(() => form.setChoice('Name.First', ['x']), 'setChoice refuses a text field');
refuses(() => form.setChoice('Choice', ['missing']), 'setChoice refuses an unknown option');
refuses(() => form.setChoice('Choice', [42]), 'setChoice refuses a non-string selection');
refuses(() => form.setChoice('Choice', {}), 'setChoice refuses a non-array selection');
refuses(() => form.setChoice('Choice', new Array(2 ** 32 - 1)), 'setChoice refuses a sparse oversized array');
expect(form.pageCount() === 1 && fieldValue(form, 'Choice') === '', 'refused choice edits leave the receiver unchanged');

// Outlines.
const pages = wasm.open(simplePdf([
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
]), undefined);
const outlineBytes = pages.setOutlines([
  {
    title: 'Chapter 1',
    destination: { page: 1, view: 'fit' },
    open: true,
    bold: true,
    children: [
      { title: 'Section 1.1', destination: { page: 2, view: 'xyz', left: 10, top: 150, zoom: 1.5 }, italic: true },
      { title: 'Section 1.2', page: 2 },
    ],
  },
  { title: 'Chapter 2', destination: { page: 2, view: 'fit-r', rect: [0, 0, 100, 200] } },
]);
expect(outlineBytes instanceof Uint8Array, 'setOutlines returns updated PDF bytes');
const outlined = wasm.open(outlineBytes, undefined);
const items = outlined.outlines();
expect(outlined.hasOutlines() && items.length === 2, 'setOutlines writes the top-level bookmarks');
expect(items[0].title === 'Chapter 1' && items[0].open && items[0].bold && items[0].page === 1, 'setOutlines writes title, flags and destination page');
expect(items[0].children.length === 2 && items[0].children[0].title === 'Section 1.1' && items[0].children[0].italic && items[0].children[0].page === 2, 'setOutlines nests children with their flags');
expect(items[0].children[1].title === 'Section 1.2' && items[1].page === 2, 'setOutlines accepts the flat page shorthand');
expect(new TextDecoder().decode(outlineBytes).includes('/XYZ'), 'setOutlines writes the requested destination view');
const clearedOutlines = wasm.open(outlined.clearOutlines(), undefined);
expect(!clearedOutlines.hasOutlines() && clearedOutlines.outlines().length === 0, 'clearOutlines removes the outline tree');
const emptiedOutlines = wasm.open(outlined.setOutlines([]), undefined);
expect(!emptiedOutlines.hasOutlines(), 'setOutlines with an empty array clears the tree');
refuses(() => pages.setOutlines('not an array'), 'setOutlines refuses a non-array');
refuses(() => pages.setOutlines([{ open: true }]), 'setOutlines refuses a missing title');
refuses(() => pages.setOutlines([{ title: 'X', extra: true }]), 'setOutlines refuses an unknown field');
refuses(() => pages.setOutlines([{ title: 'X', destination: { page: 0 } }]), 'setOutlines refuses a zero page');
refuses(() => pages.setOutlines([{ title: 'X', destination: { page: 1, view: 'nope' } }]), 'setOutlines refuses an unknown view');
refuses(() => pages.setOutlines([{ title: 'X', destination: { page: 1, view: 'fit', top: 10 } }]), 'setOutlines refuses fields a view does not take');
refuses(() => pages.setOutlines([{ title: 'X', destination: { page: 9 } }]), 'setOutlines refuses a destination page past the end');
refuses(() => pages.setOutlines([{ title: 'X', page: 1, destination: { page: 1 } }]), 'setOutlines refuses both destination and page');
refuses(() => pages.setOutlines(new Array(2 ** 32 - 1)), 'setOutlines refuses a sparse oversized array');
refuses(() => pages.setOutlines([{ title: 'X', children: new Array(2 ** 32 - 1) }]), 'setOutlines refuses sparse oversized children');
let deepOutline = { title: 'Deep' };
for (let level = 0; level < 200; level += 1) {
  deepOutline = { title: `Deep ${level}`, children: [deepOutline] };
}
refuses(() => pages.setOutlines([deepOutline]), 'setOutlines refuses a deeply nested outline tree');
const cyclicOutline = { title: 'Cycle' };
cyclicOutline.children = [cyclicOutline];
refuses(() => pages.setOutlines([cyclicOutline]), 'setOutlines refuses a cyclic outline tree');
expect(!pages.hasOutlines(), 'refused outline edits leave the receiver unchanged');

// Outline title colours.
const colouredBytes = pages.setOutlines([
  {
    title: 'Coloured',
    page: 1,
    colour: [1, 0, 0],
    children: [{ title: 'Child', page: 2, colour: [0, 0.5, 1] }],
  },
  { title: 'Plain', page: 2 },
]);
const coloured = wasm.open(colouredBytes, undefined);
const colouredItems = coloured.outlines();
expect(
  colouredItems.length === 2 &&
    colouredItems[0].colour.length === 3 &&
    colouredItems[0].colour[0] === 1 &&
    colouredItems[0].colour[1] === 0 &&
    colouredItems[0].colour[2] === 0 &&
    colouredItems[0].children[0].colour[0] === 0 &&
    colouredItems[0].children[0].colour[1] === 0.5 &&
    colouredItems[0].children[0].colour[2] === 1 &&
    colouredItems[1].colour === null,
  `setOutlines colours: ${JSON.stringify(colouredItems)}`,
);
const clearedColour = wasm.open(
  coloured.setOutlines([{ title: 'Coloured', page: 1 }]),
  undefined,
);
expect(
  clearedColour.outlines()[0].colour === null,
  'setOutlines clears a title colour when it is omitted',
);
refuses(
  () => pages.setOutlines([{ title: 'X', page: 1, colour: [1, 2, 0] }]),
  'setOutlines refuses an out-of-range outline colour',
);
refuses(
  () => pages.setOutlines([{ title: 'X', page: 1, colour: [1, 0] }]),
  'setOutlines refuses an outline colour with the wrong length',
);
refuses(
  () => pages.setOutlines([{ title: 'X', page: 1, colour: 'red' }]),
  'setOutlines refuses a non-array outline colour',
);
refuses(
  () => pages.setOutlines([{ title: 'X', page: 1, colour: [1, Number.NaN, 0] }]),
  'setOutlines refuses a non-finite outline colour',
);
expect(!pages.hasOutlines(), 'refused colour outline edits leave the receiver unchanged');

// Rectilinear measurements.
const measuredBytes = original.setPageMeasurement(0, { subtype: 'RL', scaleRatio: '1 in = 1 ft' });
expect(measuredBytes instanceof Uint8Array, 'setPageMeasurement returns updated PDF bytes');
const measured = wasm.open(measuredBytes, undefined);
const measures = measured.measurements(0);
expect(measured.pageHasMeasurements(0) && measures.length === 1 && measures[0].subtype === 'RL' && measures[0].scaleRatio === '1 in = 1 ft', 'setPageMeasurement round-trips through measurements');
const clearedMeasure = wasm.open(measured.clearPageMeasurement(0), undefined);
expect(!clearedMeasure.pageHasMeasurements(0) && clearedMeasure.measurements(0).length === 0, 'clearPageMeasurement removes the page measure');
refuses(() => original.setPageMeasurement(0, { subtype: '' }), 'setPageMeasurement refuses an empty subtype');
refuses(() => original.setPageMeasurement(0, { scaleRatio: '1:1' }), 'setPageMeasurement refuses a missing subtype');
refuses(() => original.setPageMeasurement(0, 'RL'), 'setPageMeasurement refuses a non-object');
refuses(() => original.setPageMeasurement(9, { subtype: 'RL' }), 'setPageMeasurement refuses a page past the end');

// Geospatial measurements.
const geospatial = {
  bounds: [0, 0, 0, 1, 1, 1, 1, 0],
  gcs: { type: 'GEOGCS', epsg: 4326, wkt: 'GEOGCS["WGS 84"]' },
  dcs: { type: 'PROJCS', epsg: 3857, wkt: 'PROJCS["Web Mercator"]' },
  pdu: ['M', 'SQM', 'DEG'],
  gpts: [51.5, -0.12, 48.85, 2.35],
  lpts: [0, 0, 1, 1],
  pcsm: [1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0],
};
const geoBytes = original.setPageGeospatial(0, geospatial);
expect(geoBytes instanceof Uint8Array, 'setPageGeospatial returns updated PDF bytes');
const geoDoc = wasm.open(geoBytes, undefined);
const geo = geoDoc.geospatial(0);
expect(
  geoDoc.pageHasGeospatial(0) && geo && geo.gcs.type === 'GEOGCS' && geo.gcs.epsg === 4326 &&
    geo.gcs.wkt === 'GEOGCS["WGS 84"]' && geo.dcs.epsg === 3857 && geo.pdu.join(' ') === 'M SQM DEG' &&
    geo.bounds.length === 8 && geo.gpts.join(',') === '51.5,-0.12,48.85,2.35' && geo.lpts.length === 4 && geo.pcsm.length === 12,
  `setPageGeospatial round-trips through geospatial: ${JSON.stringify(geo)}`,
);
const clearedGeo = wasm.open(geoDoc.clearPageGeospatial(0), undefined);
expect(clearedGeo.geospatial(0) === null && !clearedGeo.pageHasGeospatial(0), 'clearPageGeospatial removes the geospatial measure');
refuses(() => original.setPageGeospatial(0, { gpts: [1, 2] }), 'setPageGeospatial refuses missing gcs');
refuses(() => original.setPageGeospatial(0, { gcs: {}, pcsm: [1, 2] }), 'setPageGeospatial refuses a short pcsm');
refuses(() => original.setPageGeospatial(0, { gcs: { epsg: 4.5 } }), 'setPageGeospatial refuses a fractional epsg');
refuses(() => original.setPageGeospatial(0, { gcs: {}, bounds: [NaN] }), 'setPageGeospatial refuses non-finite numbers');
refuses(() => original.setPageGeospatial(0, { gcs: {}, bounds: new Array(2 ** 32 - 1) }), 'setPageGeospatial refuses a sparse oversized number array');
refuses(() => original.setPageGeospatial(0, { gcs: {}, pdu: new Array(2 ** 32 - 1) }), 'setPageGeospatial refuses a sparse oversized string array');
refuses(() => original.setPageGeospatial(9, geospatial), 'setPageGeospatial refuses a page past the end');

// Catalog requirements.
const requirementBytes = original.setRequirements([
  { requirementType: 'Requirement', subtype: 'PDFA', version: '1', info: 'Archive' },
  { subtype: 'Other' },
]);
expect(requirementBytes instanceof Uint8Array, 'setRequirements returns updated PDF bytes');
const required = wasm.open(requirementBytes, undefined);
const requirements = required.requirements();
expect(
  required.hasRequirements() && requirements.length === 2 && requirements[0].requirementType === 'Requirement' &&
    requirements[0].subtype === 'PDFA' && requirements[0].version === '1' && requirements[0].info === 'Archive' &&
    requirements[1].subtype === 'Other' && requirements[1].requirementType == null,
  `setRequirements round-trips through requirements: ${JSON.stringify(requirements)}`,
);
const clearedRequirements = wasm.open(required.clearRequirements(), undefined);
expect(!clearedRequirements.hasRequirements() && clearedRequirements.requirements().length === 0, 'clearRequirements removes the catalog array');
const emptyRequirements = wasm.open(required.setRequirements([]), undefined);
expect(!emptyRequirements.hasRequirements(), 'setRequirements with an empty array clears the catalog array');
refuses(() => original.setRequirements('nope'), 'setRequirements refuses a non-array');
refuses(() => original.setRequirements([{ version: '1' }]), 'setRequirements refuses a missing subtype');
refuses(() => original.setRequirements([{ subtype: '' }]), 'setRequirements refuses an empty subtype');
refuses(() => original.setRequirements([{ subtype: 42 }]), 'setRequirements refuses a non-string subtype');
refuses(() => original.setRequirements(new Array(2 ** 32 - 1)), 'setRequirements refuses a sparse oversized array');

// Page piece info.
const pieceBytes = original.setPagePiece(0, 'Writer', {
  lastModified: 'D:20261216120000Z',
  private: { X: 1 },
});
expect(pieceBytes instanceof Uint8Array, 'setPagePiece returns updated PDF bytes');
const pieceDoc = wasm.open(pieceBytes, undefined);
const pieces = pieceDoc.pagePieceInfo(0);
expect(
  pieceDoc.pageHasPieceInfo(0) && pieces.length === 1 && pieces[0].application === 'Writer' &&
    pieces[0].lastModified === 'D:20261216120000Z' && pieces[0].privateType === 'dictionary',
  `setPagePiece round-trips through pagePieceInfo: ${JSON.stringify(pieces)}`,
);
const secondPiece = wasm.open(pieceDoc.setPagePiece(0, 'Other', 'blob'), undefined);
expect(secondPiece.pagePieceInfo(0).length === 2 && secondPiece.pagePieceInfo(0).find((piece) => piece.application === 'Other').privateType === 'string', 'setPagePiece accepts a direct private value');
const streamPiece = wasm.open(pieceDoc.setPagePiece(0, 'Binary', { private: new Uint8Array([1, 2]) }), undefined);
expect(streamPiece.pagePieceInfo(0).find((piece) => piece.application === 'Binary').privateType === 'stream', 'setPagePiece stores a Uint8Array as a stream');
const removedPiece = wasm.open(pieceDoc.clearPagePiece(0, 'Writer'), undefined);
expect(removedPiece.pagePieceInfo(0).length === 0 && !removedPiece.pageHasPieceInfo(0), 'clearPagePiece removes one application entry');
const twoPieces = wasm.open(pieceDoc.setPagePiece(0, 'Other', 'blob'), undefined);
const oneLeft = wasm.open(twoPieces.clearPagePiece(0, 'Writer'), undefined);
const left = oneLeft.pagePieceInfo(0);
expect(left.length === 1 && left[0].application === 'Other', 'clearPagePiece preserves other applications');
refuses(() => original.setPagePiece(0, 'Writer', { lastModified: 'not a date' }), 'setPagePiece refuses an invalid date');
refuses(() => original.setPagePiece(0, '', { lastModified: 'D:20261216120000Z' }), 'setPagePiece refuses an empty application name');
refuses(() => original.setPagePiece(0, 'Writer', new Array(2 ** 32 - 1)), 'setPagePiece refuses a sparse oversized private value');
refuses(() => original.setPagePiece(9, 'Writer', {}), 'setPagePiece refuses a page past the end');
refuses(() => original.clearPagePiece(0, ''), 'clearPagePiece refuses an empty application name');
expect(!original.pageHasPieceInfo(0) && !original.hasOutlines() && !original.hasRequirements(), 'refused metadata edits leave the receiver unchanged');
