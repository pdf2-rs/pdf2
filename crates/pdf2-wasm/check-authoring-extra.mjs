// Node-side tests for the authoring-completeness batch: viewer preferences
// print fields, /MarkInfo, page-level XMP metadata, structured page-label
// ranges and editing parity. Imported by check.mjs.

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
const bytes = (text) => new TextEncoder().encode(text);
const decode = (value) => new TextDecoder().decode(value);

const builder = new wasm.PdfBuilder();
builder.addPage();
builder.addPage();
builder.setViewerPreferences({
  hideToolbar: true,
  printPageRange: [[0, 1]],
  numCopies: 2,
  enforce: ['HideToolbar', 'NumCopies'],
});
builder.setMarkInfo({ marked: true, suspects: true, userProperties: true });
builder.setPageLabels([{ start: 0, style: 'D', prefix: 'p-', first: 1 }]);
builder.setPageMetadata(0, bytes('<?xpacket begin=""?><page-xmp/>'));
const builtBytes = builder.save();
const built = wasm.open(builtBytes, undefined);

const viewer = built.viewerPreferences();
expect(
  viewer &&
    viewer.hideToolbar === true &&
    JSON.stringify(viewer.printPageRange) === '[[0,1]]' &&
    viewer.numCopies === 2 &&
    JSON.stringify(viewer.enforce) === '["HideToolbar","NumCopies"]',
  `viewer print fields round-trip: ${JSON.stringify(viewer)}`,
);
refuses(
  () => builder.setViewerPreferences({ printPageRange: [[1, 0]] }),
  'setViewerPreferences refuses a descending print page range',
);
refuses(
  () => builder.setViewerPreferences({ numCopies: 0 }),
  'setViewerPreferences refuses zero copies',
);
refuses(
  () => builder.setViewerPreferences({ enforce: ['NotAKey'] }),
  'setViewerPreferences refuses an unknown enforced key',
);

const info = built.markInfo();
expect(
  info &&
    info.marked === true &&
    info.suspects === true &&
    info.userProperties === true,
  `mark info round-trip: ${JSON.stringify(info)}`,
);
refuses(
  () => builder.setMarkInfo({ marked: 'yes' }),
  'setMarkInfo refuses a non-boolean flag',
);
expect(
  built.pageMetadata(1) === null,
  'a page without /Metadata returns null',
);
const pageXmp = built.pageMetadata(0);
expect(
  pageXmp instanceof Uint8Array && decode(pageXmp) === '<?xpacket begin=""?><page-xmp/>',
  `page metadata round-trip: ${pageXmp}`,
);

expect(built.pageMetadataFields(1) === null, 'a page without metadata has no structured fields');
expect(
  built.pageMetadataFields(0) !== null &&
    built.pageMetadataFields(0).title === null &&
    Array.isArray(built.pageMetadataFields(0).keywords),
  'structured page metadata fields have the catalog shape',
);
const structuredPageXmp =
  "<x:xmpmeta xmlns:x='adobe:ns:meta/'><rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>" +
  "<rdf:Description xmlns:dc='http://purl.org/dc/elements/1.1/' xmlns:pdf='http://ns.adobe.com/pdf/1.3/'>" +
  "<dc:title><rdf:Alt><rdf:li xml:lang='x-default'>Wasm Page Title</rdf:li></rdf:Alt></dc:title>" +
  "<dc:creator><rdf:Seq><rdf:li>Ada</rdf:li></rdf:Seq></dc:creator>" +
  "<pdf:Producer>pdf2</pdf:Producer>" +
  "<dc:subject><rdf:Bag><rdf:li>wasm-tag</rdf:li></rdf:Bag></dc:subject>" +
  '</rdf:Description></rdf:RDF></x:xmpmeta>';
const structuredPage = wasm.open(
  built.setPageMetadata(0, bytes(structuredPageXmp)),
  undefined,
);
const structuredFields = structuredPage.pageMetadataFields(0);
expect(
  structuredFields &&
    structuredFields.title === 'Wasm Page Title' &&
    structuredFields.creator === 'Ada' &&
    structuredFields.producer === 'pdf2' &&
    JSON.stringify(structuredFields.keywords) === '["wasm-tag"]',
  `structured page metadata fields: ${JSON.stringify(structuredFields)}`,
);

const ranges = built.pageLabelRanges();
expect(
  Array.isArray(ranges) &&
    ranges.length === 1 &&
    ranges[0].start === 0 &&
    ranges[0].style === 'D' &&
    ranges[0].prefix === 'p-' &&
    ranges[0].first === 1,
  `page label ranges round-trip: ${JSON.stringify(ranges)}`,
);

// Editing parity methods on PdfDocument.
const markedBytes = built.setMarkInfo({ marked: true, suspects: false, userProperties: true });
const markedDoc = wasm.open(markedBytes, undefined);
expect(
  markedDoc.markInfo().suspects === false && markedDoc.markInfo().userProperties === true,
  'setMarkInfo updates flags on an opened document',
);
const clearedMark = wasm.open(markedDoc.clearMarkInfo(), undefined);
expect(clearedMark.markInfo() === null, 'clearMarkInfo removes /MarkInfo');

const pageMetaBytes = built.setPageMetadata(1, bytes('<?xpacket begin=""?><second/>'));
const pageMetaDoc = wasm.open(pageMetaBytes, undefined);
expect(
  decode(pageMetaDoc.pageMetadata(1)) === '<?xpacket begin=""?><second/>',
  'setPageMetadata attaches metadata to a page',
);
const clearedMeta = wasm.open(pageMetaDoc.clearPageMetadata(1), undefined);
expect(clearedMeta.pageMetadata(1) === null, 'clearPageMetadata removes page metadata');

const fieldsBytes = built.setMetadataFields({ title: 'Edited title', producer: 'pdf2' });
const fieldsDoc = wasm.open(fieldsBytes, undefined);
expect(
  fieldsDoc.metadataFields().title === 'Edited title' &&
    fieldsDoc.metadataFields().producer === 'pdf2',
  `setMetadataFields updates structured XMP: ${JSON.stringify(fieldsDoc.metadataFields())}`,
);
refuses(
  () => built.setMetadataFields({ unknown: 'x' }),
  'setMetadataFields refuses an unknown field',
);

const pieceBuilder = new wasm.PdfBuilder();
pieceBuilder.addPage();
pieceBuilder.setPagePiece(0, 'App', { lastModified: 'D:20261222120000Z', private: { a: 1 } });
const pieceDoc = wasm.open(pieceBuilder.save(), undefined);
expect(pieceDoc.pagePieceInfo(0).length === 1, 'setPagePiece writes an entry');
const clearedPiece = wasm.open(pieceDoc.clearPagePieceInfo(0), undefined);
expect(clearedPiece.pagePieceInfo(0).length === 0, 'clearPagePieceInfo removes all entries');
const builderCleared = new wasm.PdfBuilder();
builderCleared.addPage();
builderCleared.setPagePiece(0, 'App', { private: 'x' });
builderCleared.clearPagePieceInfo(0);
expect(
  wasm.open(builderCleared.save(), undefined).pagePieceInfo(0).length === 0,
  'PdfBuilder.clearPagePieceInfo removes all entries',
);

const parityDoc = wasm.open(builtBytes, undefined);
const extBytes = parityDoc.setDeveloperExtensions([{ developer: 'TMP', baseVersion: '2.0' }]);
const extDoc = wasm.open(extBytes, undefined);
expect(extDoc.hasExtensions() && extDoc.extensions()[0].developer === 'TMP', 'setDeveloperExtensions on edit');
expect(
  wasm.open(extDoc.clearDeveloperExtensions(), undefined).hasExtensions() === false,
  'clearDeveloperExtensions on edit',
);
const profile = new Uint8Array([1, 2, 3, 4]);
const intentBytes = parityDoc.setOutputIntents([
  {
    subtype: 'GTS_PDFA1',
    outputConditionIdentifier: 'FOGRA39',
    profile,
    profileComponents: 4,
  },
]);
const intentDoc = wasm.open(intentBytes, undefined);
expect(intentDoc.hasOutputIntents() && intentDoc.outputIntents().length === 1, 'setOutputIntents on edit');
expect(
  wasm.open(intentDoc.clearOutputIntents(), undefined).hasOutputIntents() === false,
  'clearOutputIntents on edit',
);
const flattened = parityDoc.flattenAllAnnotations();
expect(flattened instanceof Uint8Array && flattened.length > 0, 'flattenAllAnnotations returns bytes');

console.log('authoring-extra checks passed');
