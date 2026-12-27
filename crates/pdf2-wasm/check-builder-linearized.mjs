// Linearized PdfBuilder output checks, split out of check-builder-pdf2.mjs to
// keep that file under the 500-line limit.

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

// Linearized output: single-page PDF 2.0 metadata, XMP overlay, reopenability
// and refusals for features needing conditional hint tables.
const linearPdf2 = new wasm.PdfBuilder();
linearPdf2.addPage(200, 200, 'BT /F1 12 Tf 10 100 Td (Linear PDF 2) Tj ET');
linearPdf2.setPageMeasurement(0, { subtype: 'RL', scaleRatio: '1 in = 1 ft' });
linearPdf2.setPagePiece(0, 'Writer', {
  lastModified: 'D:20261221120000Z',
  private: new Uint8Array([7, 8]),
});
linearPdf2.setMetadata(
  '<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title><rdf:Alt><rdf:li xml:lang="x-default">Linear XMP</rdf:li></rdf:Alt></dc:title></rdf:Description></rdf:RDF></x:xmpmeta>',
);
const linearPdf2Doc = wasm.open(linearPdf2.saveLinearized(), undefined);
const linearMeasure = linearPdf2Doc.measurements(0);
const linearPieces = linearPdf2Doc.pagePieceInfo(0);
expect(
  linearPdf2Doc.isLinearized() &&
    linearPdf2Doc.text(0).includes('Linear PDF 2') &&
    linearPdf2Doc.metadata().includes('Linear XMP'),
  'saveLinearized reopens a single PDF 2.0 page with its XMP metadata',
);
expect(
  linearMeasure.length === 1 &&
    linearMeasure[0].scaleRatio === '1 in = 1 ft' &&
    linearPieces.length === 1 &&
    linearPieces[0].privateType === 'stream',
  `linearized PDF 2.0 page metadata round-trips: ${JSON.stringify(linearMeasure)} / ${JSON.stringify(linearPieces)}`,
);
const linearAttached = new wasm.PdfBuilder();
linearAttached.addPage();
linearAttached.attachFile('note.txt', bytes('linearized'));
refuses(
  () => linearAttached.saveLinearized(),
  'saveLinearized refuses embedded files without an embedded-file hint table',
);
const linearLabels = new wasm.PdfBuilder();
linearLabels.addPage();
linearLabels.setPageLabels([{ start: 0, style: 'D' }]);
refuses(
  () => linearLabels.saveLinearized(),
  'saveLinearized refuses page labels without a page-label hint table',
);
const linearDestinations = new wasm.PdfBuilder();
linearDestinations.addPage();
linearDestinations.setNamedDestinations([{ name: 'start', page: 1 }]);
refuses(
  () => linearDestinations.saveLinearized(),
  'saveLinearized refuses named destinations without a named-destination hint table',
);
const linearInfo = new wasm.PdfBuilder();
linearInfo.addPage();
linearInfo.setTitle('Linear Info');
refuses(
  () => linearInfo.saveLinearized(),
  'saveLinearized refuses Info fields without an information hint table',
);
expect(
  wasm.open(linearAttached.save(), undefined).attachments().length === 1 &&
    wasm.open(linearLabels.save(), undefined).pageLabels()[0] === '1' &&
    wasm.open(linearDestinations.save(), undefined).namedDestinationNames().join(',') === 'start' &&
    wasm.open(linearInfo.save(), undefined).infoFields().title === 'Linear Info',
  'refused saveLinearized calls leave the builders reusable for save',
);
