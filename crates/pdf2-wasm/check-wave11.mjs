// Node-side tests for wave 11 authoring: additional actions, collections,
// annotation replies and choice-field options.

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
function simplePdf(objects) {
  let out = '%PDF-2.0\n';
  const offsets = [];
  objects.forEach((body, index) => {
    offsets.push(out.length);
    out += `${index + 1} 0 obj\n${body}\nendobj\n`;
  });
  const xref = out.length;
  out += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  for (const offset of offsets) out += `${String(offset).padStart(10, '0')} 00000 n \n`;
  out += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return new TextEncoder().encode(out);
}

// PdfBuilder: catalog/page additional actions and collection round-trip.
const builder = new wasm.PdfBuilder();
builder.addPage();
builder.addPage();
builder.setCatalogAdditionalActions({
  willClose: { action: 'uri', target: 'https://example.com/close' },
  willPrint: { action: 'goto', page: 2, kind: 'fit' },
  didSave: { action: 'hide', fields: ['A'], hidden: false },
});
builder.setPageAdditionalActions(0, { open: { action: 'launch', file: 'viewer.exe' } });
builder.setCollection({
  view: 'D',
  sort: { key: 'Title', ascending: true },
  fields: [
    { name: 'Title', subtype: 'S', order: 0 },
    { name: 'Created', subtype: 'D', order: 1, readOnly: true },
  ],
});
refuses(
  () => builder.setCollection({ view: 'Q' }),
  'setCollection refuses an unknown view',
);
refuses(
  () => builder.setCatalogAdditionalActions({ willClose: { action: 'other', target: 'x' } }),
  'setCatalogAdditionalActions refuses an unmodelled action',
);
refuses(
  () => builder.setPageAdditionalActions(0, { open: { action: 'goto', page: 99 } }),
  'setPageAdditionalActions refuses an out-of-range destination page',
);
const built = wasm.open(builder.save(), undefined);
const catalogActions = built.catalogAdditionalActions();
expect(
  catalogActions &&
    catalogActions.willClose.action === 'uri' &&
    catalogActions.willClose.target === 'https://example.com/close' &&
    catalogActions.willPrint.action === 'goto' &&
    catalogActions.willPrint.page === 2 &&
    catalogActions.willPrint.kind === 'fit' &&
    catalogActions.didSave.action === 'hide' &&
    catalogActions.didSave.hidden === false &&
    catalogActions.didSave.fields.length === 1,
  `builder catalog additional actions: ${JSON.stringify(catalogActions)}`,
);
const pageActions = built.pageAdditionalActions(0);
expect(
  pageActions && pageActions.open.action === 'launch' && pageActions.open.file === 'viewer.exe',
  `builder page additional actions: ${JSON.stringify(pageActions)}`,
);
const collection = built.collection();
expect(
  collection &&
    collection.view === 'D' &&
    collection.sort.key === 'Title' &&
    collection.sort.ascending === true &&
    collection.fields.length === 2 &&
    collection.fields[1].name === 'Created' &&
    collection.fields[1].subtype === 'D' &&
    collection.fields[1].readOnly === true,
  `builder collection: ${JSON.stringify(collection)}`,
);
builder.clearCatalogAdditionalActions();
const cleared = wasm.open(builder.save(), undefined);
expect(cleared.catalogAdditionalActions() == null, 'clearCatalogAdditionalActions removes /AA');
builder.clearCollection();
const clearedCollection = wasm.open(builder.save(), undefined);
expect(clearedCollection.collection() == null, 'clearCollection removes /Collection');
const clearedPage = wasm.open(built.clearPageAdditionalActions(0), undefined);
expect(clearedPage.pageAdditionalActions(0) == null, 'clearPageAdditionalActions removes /AA');

// Editing path twice over one simple document.
function twoPages() {
  return simplePdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>',
  ]);
}
const editBase = wasm.open(twoPages(), undefined);
const withCatalog = wasm.open(
  editBase.setCatalogAdditionalActions({ willSave: { action: 'named', name: 'Save' } }),
  undefined,
);
expect(
  withCatalog.catalogAdditionalActions().willSave.name === 'Save',
  'setCatalogAdditionalActions names /Named',
);
expect(
  wasm.open(withCatalog.clearCatalogAdditionalActions(), undefined).catalogAdditionalActions() ==
    null,
  'clearCatalogAdditionalActions on an edited document',
);
const withPage = wasm.open(
  editBase.setPageAdditionalActions(1, { close: { action: 'hide', fields: ['A'], hidden: false } }),
  undefined,
);
const close = withPage.pageAdditionalActions(1).close;
expect(
  close && close.action === 'hide' && close.hidden === false && close.fields[0] === 'A',
  `setPageAdditionalActions writes /Hide: ${JSON.stringify(close)}`,
);
const withCollection = wasm.open(
  editBase.setCollection({ view: 'T', fields: [{ name: 'Title', subtype: 'S' }] }),
  undefined,
);
expect(
  withCollection.collection().view === 'T' && withCollection.collection().fields.length === 1,
  'setCollection on an edited document',
);
expect(
  wasm.open(withCollection.clearCollection(), undefined).collection() == null,
  'clearCollection on an edited document',
);

// Annotation reply threading.
const annotations = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>',
    '<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] >>',
    '<< /Type /Annot /Subtype /Text /Rect [10 0 20 10] >>',
  ]),
  undefined,
);
expect(
  annotations.pageAnnotationReplies(0).every((reply) => reply == null),
  'annotations without /IRT read as null',
);
const replied = wasm.open(annotations.setAnnotationReply(0, 1, 0, 'group'), undefined);
const reply = replied.pageAnnotationReplies(0)[1];
expect(
  reply && reply.targetIndex === 0 && reply.kind === 'group' && typeof reply.target === 'string',
  `setAnnotationReply round-trip: ${JSON.stringify(reply)}`,
);
refuses(
  () => replied.setAnnotationReply(0, 0, 1, 'reply'),
  'setAnnotationReply refuses a cycle',
);
refuses(() => replied.setAnnotationReply(0, 1, 1, 'reply'), 'setAnnotationReply refuses self');
refuses(
  () => replied.setAnnotationReply(0, 1, 0, 'sideways'),
  'setAnnotationReply refuses an unknown kind',
);
const replyCleared = wasm.open(replied.clearAnnotationReply(0, 1), undefined);
expect(replyCleared.pageAnnotationReplies(0)[1] == null, 'clearAnnotationReply removes /IRT');

// Choice-field /Opt option editing.
const choice = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /AcroForm 5 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [6 0 R] >>',
    '<< >>',
    '<< /Fields [6 0 R] /DA (/Helv 12 Tf 0 g) >>',
    '<< /Type /Annot /Subtype /Widget /T (Country) /FT /Ch /Rect [0 0 100 20] /Opt [(Alpha) (Beta)] >>',
  ]),
  undefined,
);
const choiceEdited = wasm.open(
  choice.setFieldOptions('Country', ['Alpha', { export: 'DE', display: 'Germany' }]),
  undefined,
);
const choices = choiceEdited.fieldChoices('Country');
expect(
  choices &&
    choices.length === 2 &&
    choices[0].export === 'Alpha' &&
    choices[1].export === 'DE' &&
    choices[1].display === 'Germany',
  `setFieldOptions round-trip: ${JSON.stringify(choices)}`,
);
refuses(
  () => choiceEdited.setFieldOptions('Country', [{ export: 'A' }, { export: 'A', display: 'B' }]),
  'setFieldOptions refuses duplicate exports',
);
refuses(() => choiceEdited.setFieldOptions('Missing', ['A']), 'setFieldOptions refuses unknown field');
const choicesCleared = wasm.open(choiceEdited.clearFieldOptions('Country'), undefined);
expect(
  choicesCleared.fieldChoices('Country').length === 0,
  'clearFieldOptions removes /Opt',
);
