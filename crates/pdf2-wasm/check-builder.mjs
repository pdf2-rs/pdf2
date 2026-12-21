// Node-side tests for the PdfBuilder document-creation API. Imported by
// check.mjs at the end of the smoke run.

import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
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

// Defaults: a blank US Letter page, no pages until addPage is called.
const defaults = new wasm.PdfBuilder();
expect(defaults.pageCount() === 0, 'a new PdfBuilder starts with no pages');
defaults.addPage();
expect(defaults.pageCount() === 1, 'addPage appends a default page');
const defaultBytes = defaults.save();
expect(defaultBytes instanceof Uint8Array, 'save returns a Uint8Array');
const defaultDoc = wasm.open(defaultBytes, undefined);
expect(defaultDoc.version() === '2.0', 'builder writes a PDF 2.0 header');
expect(defaultDoc.pageCount() === 1, 'saved default page opens');
expect(
  Math.round(defaultDoc.pageSize(0)[0]) === 612 &&
    Math.round(defaultDoc.pageSize(0)[1]) === 792,
  `default page size is 612x792: ${JSON.stringify(defaultDoc.pageSize(0))}`,
);
expect(defaultDoc.hasMetadata(), 'a builder document carries default XMP metadata');

// Pages, content (string and Uint8Array), rendering and text extraction.
const builder = new wasm.PdfBuilder();
builder.addPage(
  200,
  120,
  '1 0 0 rg 0 0 200 120 re f BT /F1 18 Tf 20 60 Td (Builder Page) Tj ET',
);
builder.addPage(undefined, undefined, undefined);
const arrayContent = new TextEncoder().encode(
  'BT /F1 12 Tf 10 20 Td (Bytes Content) Tj ET',
);
builder.addPage(100, 100, arrayContent);
expect(builder.pageCount() === 3, 'pageCount counts every appended page');
const saved = builder.save();
const built = wasm.open(saved, undefined);
expect(built.pageCount() === 3, 'all builder pages round-trip through open');
const firstSize = built.pageSize(0);
expect(
  Math.round(firstSize[0]) === 200 && Math.round(firstSize[1]) === 120,
  `explicit page size round-trips: ${JSON.stringify(firstSize)}`,
);
expect(built.text(0).includes('Builder Page'), 'string content is extractable');
expect(built.text(1) === '', 'omitted content leaves a blank page');
expect(built.text(2).includes('Bytes Content'), 'Uint8Array content is extractable');
const pixels = built.renderPage(0, 1);
expect(pixels instanceof Uint8ClampedArray, 'renderPage renders a created page');
expect(
  pixels.length === 200 * 120 * 4,
  `created page renders at its size: ${pixels.length}`,
);
expect(
  pixels[0] === 255 && pixels[1] === 0 && pixels[2] === 0 && pixels[3] === 255,
  'created page content paints the expected colour',
);
// The bytes are ordinary openable PDF, so the existing editor chains on them.
const edited = wasm.open(built.addPage('BT /F1 12 Tf 10 10 Td (Added) Tj ET'), undefined);
expect(edited.pageCount() === 4 && edited.text(3).includes('Added'), 'PdfDocument edits chain on builder output');

// Saving does not consume or mutate the builder.
const reusable = new wasm.PdfBuilder();
reusable.addPage(100, 100);
const firstSave = reusable.save();
reusable.addPage(100, 100);
const secondSave = reusable.save();
expect(wasm.open(firstSave, undefined).pageCount() === 1, 'an earlier save keeps its pages');
expect(wasm.open(secondSave, undefined).pageCount() === 2, 'a later save sees added pages');

// Info fields: grouped object, individual setters, clearing, and date validation.
const infoBuilder = new wasm.PdfBuilder();
infoBuilder.addPage();
infoBuilder.setInfoFields({
  title: 'Built Title',
  author: 'Ada Lovelace',
  subject: 'Builder Subject',
  keywords: 'pdf, wasm',
  creator: 'test suite',
  producer: 'pdf2-wasm tests',
  creationDate: 'D:20261221120000Z',
  modDate: 'D:20261221130000Z',
});
const info = wasm.open(infoBuilder.save(), undefined).infoFields();
expect(
  info.title === 'Built Title' &&
    info.author === 'Ada Lovelace' &&
    info.subject === 'Builder Subject' &&
    info.keywords === 'pdf, wasm' &&
    info.creator === 'test suite' &&
    info.producer === 'pdf2-wasm tests' &&
    info.creationDate === 'D:20261221120000Z' &&
    info.modificationDate === 'D:20261221130000Z',
  `setInfoFields round-trips every field: ${JSON.stringify(info)}`,
);
const individual = new wasm.PdfBuilder();
individual.addPage();
individual.setTitle('Individual');
individual.setAuthor('Grace');
individual.setSubject('Subject');
individual.setKeywords('one two');
individual.setCreator('Creator');
individual.setProducer('Producer');
individual.setCreationDate('D:20260102030405Z');
individual.setModDate('D:20260203040506+02\'30\'');
const individualInfo = wasm.open(individual.save(), undefined).infoFields();
expect(
  individualInfo.title === 'Individual' &&
    individualInfo.author === 'Grace' &&
    individualInfo.subject === 'Subject' &&
    individualInfo.keywords === 'one two' &&
    individualInfo.creator === 'Creator' &&
    individualInfo.producer === 'Producer' &&
    individualInfo.creationDate === 'D:20260102030405Z' &&
    individualInfo.modificationDate === 'D:20260203040506+02\'30\'',
  `individual Info setters round-trip: ${JSON.stringify(individualInfo)}`,
);
individual.setTitle(null);
individual.setCreationDate(null);
const clearedInfo = wasm.open(individual.save(), undefined).infoFields();
expect(
  (clearedInfo.title === null || clearedInfo.title === undefined) &&
    (clearedInfo.creationDate === null || clearedInfo.creationDate === undefined) &&
    clearedInfo.author === 'Grace',
  'null clears an Info field and preserves the rest',
);
const aliasInfo = new wasm.PdfBuilder();
aliasInfo.addPage();
aliasInfo.setInfoFields({ modificationDate: 'D:20261221140000Z' });
expect(
  wasm.open(aliasInfo.save(), undefined).infoFields().modificationDate ===
    'D:20261221140000Z',
  'setInfoFields accepts modificationDate as an alias',
);
const infoRefusals = new wasm.PdfBuilder();
infoRefusals.addPage();
infoRefusals.setTitle('Keep Me');
refuses(() => infoRefusals.setInfoFields(null), 'setInfoFields refuses null');
refuses(() => infoRefusals.setInfoFields('title'), 'setInfoFields refuses a string');
refuses(() => infoRefusals.setInfoFields({ title: 42 }), 'setInfoFields refuses a non-string field');
refuses(() => infoRefusals.setInfoFields({ unknown: 'x' }), 'setInfoFields refuses an unknown field');
refuses(
  () => infoRefusals.setInfoFields({ creationDate: 'not a date' }),
  'setInfoFields refuses an invalid creation date',
);
refuses(
  () => infoRefusals.setInfoFields({ modDate: 'D:20261340000000Z' }),
  'setInfoFields refuses an invalid modification date',
);
refuses(() => infoRefusals.setTitle(42), 'setTitle refuses a non-string title');
refuses(() => infoRefusals.setCreationDate('D:202'), 'setCreationDate refuses a short year');
refuses(() => infoRefusals.setCreationDate(''), 'setCreationDate refuses an empty date');
refuses(() => infoRefusals.setModDate('D:20260230'), 'setModDate refuses an impossible day');
expect(
  wasm.open(infoRefusals.save(), undefined).infoFields().title === 'Keep Me',
  'refused Info updates leave earlier fields unchanged',
);

// XMP metadata: string and bytes, structured read-back, clear, and refusals.
const xmp = `<?xpacket begin='' id='W5M0MpCehiHzreSzNTczkc9d'?>
<x:xmpmeta xmlns:x="adobe:ns:meta/">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about="" xmlns:dc="http://purl.org/dc/elements/1.1/"
   xmlns:pdf="http://ns.adobe.com/pdf/1.3/"
   xmlns:xmp="http://ns.adobe.com/xap/1.0/">
   <dc:title><rdf:Alt><rdf:li xml:lang="x-default">XMP Title</rdf:li></rdf:Alt></dc:title>
   <dc:creator><rdf:Seq><rdf:li>XMP Creator</rdf:li></rdf:Seq></dc:creator>
   <dc:description><rdf:Alt><rdf:li xml:lang="x-default">XMP Description</rdf:li></rdf:Alt></dc:description>
   <pdf:Producer>XMP Producer</pdf:Producer>
   <xmp:CreateDate>2026-12-21T10:00:00Z</xmp:CreateDate>
   <xmp:ModifyDate>2026-12-21T11:00:00Z</xmp:ModifyDate>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
<?xpacket end="w"?>`;
const metadataBuilder = new wasm.PdfBuilder();
metadataBuilder.addPage();
metadataBuilder.setMetadata(xmp);
const metaDoc = wasm.open(metadataBuilder.save(), undefined);
expect(metaDoc.hasMetadata() && metaDoc.metadata().includes('XMP Title'), 'setMetadata accepts a string packet');
const fields = metaDoc.metadataFields();
expect(
  fields.title === 'XMP Title' &&
    fields.creator === 'XMP Creator' &&
    fields.description === 'XMP Description' &&
    fields.producer === 'XMP Producer' &&
    fields.creationDate === '2026-12-21T10:00:00Z' &&
    fields.modificationDate === '2026-12-21T11:00:00Z',
  `XMP metadata round-trips through metadataFields: ${JSON.stringify(fields)}`,
);
metadataBuilder.setMetadata(new TextEncoder().encode(xmp));
expect(
  wasm.open(metadataBuilder.save(), undefined).metadata().includes('XMP Title'),
  'setMetadata accepts a Uint8Array packet',
);
metadataBuilder.clearMetadata();
metadataBuilder.setInfoFields({ title: 'With Info' });
const defaultMeta = wasm.open(metadataBuilder.save(), undefined);
expect(
  defaultMeta.metadata().includes('pdf:Producer="pdf2"') && defaultMeta.infoFields().title === 'With Info',
  'clearMetadata restores the default XMP packet and keeps Info fields',
);
metadataBuilder.setMetadata(null);
expect(
  wasm.open(metadataBuilder.save(), undefined).metadata().includes('pdf:Producer="pdf2"'),
  'setMetadata(null) restores the default XMP packet',
);
metadataBuilder.setMetadata(xmp);
refuses(() => metadataBuilder.setMetadata(42), 'setMetadata refuses a number');
refuses(() => metadataBuilder.setMetadata({}), 'setMetadata refuses an object');
refuses(
  () => metadataBuilder.setMetadata('x'.repeat((1 << 20) + 1)),
  'setMetadata refuses metadata over 1 MiB',
);
expect(
  wasm.open(metadataBuilder.save(), undefined).metadata().includes('XMP Title'),
  'refused metadata updates leave the earlier packet unchanged',
);

// Page dimension validation and content type refusals.
const guarded = new wasm.PdfBuilder();
refuses(() => guarded.addPage(0, 100), 'addPage refuses a zero width');
refuses(() => guarded.addPage(100, 0), 'addPage refuses a zero height');
refuses(() => guarded.addPage(-10, 100), 'addPage refuses a negative width');
refuses(() => guarded.addPage(100, -10), 'addPage refuses a negative height');
refuses(() => guarded.addPage(NaN, 100), 'addPage refuses a NaN width');
refuses(() => guarded.addPage(100, Infinity), 'addPage refuses an infinite height');
refuses(() => guarded.addPage(14401, 100), 'addPage refuses a page wider than 14400 points');
refuses(() => guarded.addPage(100, 14401), 'addPage refuses a page taller than 14400 points');
refuses(() => guarded.addPage(100, 100, 42), 'addPage refuses numeric content');
refuses(() => guarded.addPage(100, 100, {}), 'addPage refuses object content');
expect(guarded.pageCount() === 0, 'refused addPage calls leave the builder empty');
guarded.addPage(14400, 1);
guarded.addPage(1, 14400);
expect(guarded.pageCount() === 2, 'addPage accepts the 14400-point page limit');

console.log('builder checks passed');
