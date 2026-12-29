// Node-side tests for wave 20: squiggly/caret/redact annotations, form reset,
// document-level piece info, attachment renaming and XMP keywords/language.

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
function pagePdf() {
  return simplePdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
  ]);
}

const doc = wasm.open(pagePdf(), undefined);
const withSquiggly = wasm.open(doc.addSquigglyAnnotation(0, [10, 10, 60, 20], [1, 0, 0], 'wave'), undefined);
expect(withSquiggly.annotations(0)[0].subtype === 'Squiggly', 'squiggly subtype');
const withCaret = wasm.open(withSquiggly.addCaretAnnotation(0, [20, 30, 40, 50], [0, 0, 1], 'caret'), undefined);
expect(withCaret.annotations(0)[1].subtype === 'Caret', 'caret subtype');
const withRedact = wasm.open(withCaret.addRedactAnnotation(0, [10, 60, 80, 80], [0, 0, 0], 'REDACTED'), undefined);
expect(withRedact.annotations(0)[2].subtype === 'Redact', 'redact subtype');
refuses(() => doc.addRedactAnnotation(0, [0, 0, 10, 10], [0, 0, 0], ''), 'redact refuses empty overlay');
const redacts = withRedact.redactAnnotations(0);
expect(
  redacts.length === 1 &&
    redacts[0].overlayText === 'REDACTED' &&
    redacts[0].quadding === 0 &&
    redacts[0].fillColor.join(',') === '0,0,0' &&
    redacts[0].repeat === null,
  `redactAnnotations: ${JSON.stringify(redacts)}`,
);
const updatedRedact = wasm.open(
  withRedact.setRedactAnnotation(0, 2, {
    overlayText: 'Updated',
    defaultAppearance: '/Helv 14 Tf 0 g',
    quadding: 2,
    fillColor: [1, 1, 1],
    repeat: true,
  }),
  undefined,
);
const updatedRedactItem = updatedRedact.redactAnnotations(0)[0];
expect(
  updatedRedactItem &&
    updatedRedactItem.overlayText === 'Updated' &&
    updatedRedactItem.defaultAppearance === '/Helv 14 Tf 0 g' &&
    updatedRedactItem.quadding === 2 &&
    updatedRedactItem.fillColor.join(',') === '1,1,1' &&
    updatedRedactItem.repeat === true,
  `setRedactAnnotation: ${JSON.stringify(updatedRedactItem)}`,
);
expect(updatedRedact.annotations(0)[2].subtype === 'Redact', 'setRedactAnnotation keeps subtype');
refuses(() => withRedact.setRedactAnnotation(0, 2, { overlayText: '' }), 'setRedactAnnotation refuses empty overlay');
refuses(() => withRedact.setRedactAnnotation(0, 2, { quadding: 4 }), 'setRedactAnnotation quadding must be 0..=2');
refuses(() => withRedact.setRedactAnnotation(0, 2, { fillColor: [2, 0, 0] }), 'setRedactAnnotation colour must be 0..=1');
refuses(() => withRedact.setRedactAnnotation(0, 0, { quadding: 1 }), 'setRedactAnnotation refuses non-Redact');
refuses(() => doc.addCaretAnnotation(0, [0, 0, 10, 10], [2, 0, 0], null), 'caret refuses bad colour');

const form = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /AcroForm 3 0 R >>',
    '<< /Type /Pages /Kids [4 0 R] /Count 1 >>',
    '<< /Fields [5 0 R] >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
    '<< /FT /Tx /T (Name) /V (Changed) /DV (Default) >>',
  ]),
  undefined,
);
const reset = wasm.open(form.resetFormField('Name'), undefined);
expect(reset.formField('Name').value === 'Default', 'resetFormField restores /DV');
const resetAll = wasm.open(form.resetForm(), undefined);
expect(resetAll.formField('Name').value === 'Default', 'resetForm restores /DV');
refuses(() => form.resetFormField('Missing'), 'resetFormField refuses unknown fields');

const pieced = wasm.open(
  doc.setDocumentPiece('Acme', 'D:20261224120000Z', 'data'),
  undefined,
);
const pieces = pieced.documentPieces();
expect(pieces.length === 1 && pieces[0].application === 'Acme', 'setDocumentPiece round-trip');
expect(pieces[0].lastModified === 'D:20261224120000Z', 'document piece date');
expect(pieces[0].privateType === 'string', 'document piece private type');
const clearedOne = wasm.open(pieced.clearDocumentPiece('Acme'), undefined);
expect(clearedOne.documentPieces().length === 0, 'clearDocumentPiece removes entry');
expect(wasm.open(pieced.clearDocumentPieceInfo(), undefined).documentPieces().length === 0, 'clearDocumentPieceInfo');

const attached = wasm.open(doc.attachFile('old.txt', new TextEncoder().encode('payload'), 'desc'), undefined);
const renamed = wasm.open(attached.renameAttachment('old.txt', 'new.txt'), undefined);
const files = renamed.attachments();
expect(files.length === 1 && files[0].name === 'new.txt', 'renameAttachment renames entry');
refuses(() => renamed.renameAttachment('old.txt', 'other.txt'), 'renameAttachment refuses unknown source');
refuses(() => renamed.renameAttachment('new.txt', '../bad'), 'renameAttachment refuses path separator');

const annotated = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [4 0 R] >>',
    '<< /Type /Annot /Subtype /Square /Rect [10 10 40 40] >>',
  ]),
  undefined,
);
const annotationAttached = wasm.open(
  annotated.attachFileToAnnotation(
    0,
    0,
    'ann.txt',
    new TextEncoder().encode('annotation payload'),
    'Annotation file',
    'Data',
  ),
  undefined,
);
const annotationFiles = annotationAttached.pageAnnotationAssociatedFiles(0, 0);
expect(
  annotationFiles.length === 1 &&
    annotationFiles[0].filename === 'ann.txt' &&
    annotationFiles[0].description === 'Annotation file' &&
    annotationFiles[0].relationship === 'Data',
  `pageAnnotationAssociatedFiles: ${JSON.stringify(annotationFiles)}`,
);
expect(
  new TextDecoder().decode(annotationAttached.pageAnnotationAssociatedFileData(0, 0, 0)) ===
    'annotation payload',
  'pageAnnotationAssociatedFileData decodes the stream',
);
refuses(
  () => annotationAttached.attachFileToAnnotation(0, 0, 'ann.txt', new Uint8Array([120]), undefined, undefined),
  'attachFileToAnnotation refuses a duplicate name',
);
refuses(
  () => annotated.attachFileToAnnotation(0, 1, 'x.txt', new Uint8Array([120]), undefined, undefined),
  'attachFileToAnnotation refuses a missing annotation',
);
refuses(
  () => annotationAttached.removeAnnotationAttachment(0, 0, 'missing.txt'),
  'removeAnnotationAttachment refuses a missing name',
);
const annotationDetached = wasm.open(
  annotationAttached.removeAnnotationAttachment(0, 0, 'ann.txt'),
  undefined,
);
expect(
  annotationDetached.pageAnnotationAssociatedFiles(0, 0).length === 0 &&
    annotationDetached.attachments().length === 1,
  'removeAnnotationAttachment keeps the embedded file and drops the annotation association',
);

const metadata = wasm.open(
  doc.setMetadataFields({ title: 'Title', keywords: ['alpha', 'beta'], language: 'en-GB' }),
  undefined,
);
const fields = metadata.metadataFields();
expect(fields.keywords.join(',') === 'alpha,beta', 'metadata keywords round-trip');
expect(fields.language === 'en-GB', 'metadata language round-trip');
refuses(() => doc.setMetadataFields({ keywords: 'not-an-array' }), 'metadata keywords must be an array');
