// Node-side tests for wave 22: push-button fields, AcroForm defaults,
// annotation rectangle differences and FreeText details.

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

const formPdf = simplePdf([
  '<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [5 0 R] >>',
  '<< /Fields [5 0 R] >>',
  '<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /Rect [10 10 120 40] /P 3 0 R >>',
]);

// Push-button field.
const form = wasm.open(formPdf, undefined);
const pushed = wasm.open(
  form.addPushButtonField(0, {
    name: 'Submit',
    rect: [10, 60, 150, 100],
    caption: 'Send',
    required: true,
  }),
  undefined,
);
const fields = pushed.formFields();
expect(
  fields.some((field) => field.name === 'Submit' && field.kind === 'Btn'),
  `addPushButtonField: ${JSON.stringify(fields)}`,
);
refuses(
  () => pushed.addPushButtonField(0, { name: 'Submit', rect: [10, 10, 50, 50] }),
  'addPushButtonField refuses a duplicate name',
);

// Form field flags.
const flagged = wasm.open(
  form.setFieldFlag('Name', 'do-not-scroll', true),
  undefined,
);
expect((flagged.formFields()[0].flags & (1 << 23)) !== 0, 'setFieldFlag do-not-scroll');
const flagged2 = wasm.open(
  wasm.open(flagged.setFieldFileSelect('Name', true), undefined)
    .setFieldDoNotSpellCheck('Name', true),
  undefined,
);
expect(
  (flagged2.formFields()[0].flags & (1 << 20)) !== 0 &&
    (flagged2.formFields()[0].flags & (1 << 22)) !== 0,
  'explicit field flag bindings',
);

// AcroForm defaults.
expect(form.formDefaultAppearance() === null, 'initial default appearance is null');
expect(form.formDefaultQuadding() === null, 'initial default quadding is null');
const defaults = wasm.open(
  wasm.open(form.setFormDefaultAppearance('/Helv 14 Tf 0 g'), undefined)
    .setFormDefaultQuadding(1),
  undefined,
);
expect(defaults.formDefaultAppearance() === '/Helv 14 Tf 0 g', 'setFormDefaultAppearance');
expect(defaults.formDefaultQuadding() === 1, 'setFormDefaultQuadding');
refuses(() => form.setFormDefaultQuadding(3), 'quadding must be 0..=2');

// Annotation rectangle differences and FreeText details.
const annotated = simplePdf([
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R 5 0 R] >>',
  '<< /Type /Annot /Subtype /FreeText /Rect [10 10 120 50] /Contents (Note) >>',
  '<< /Type /Annot /Subtype /Square /Rect [150 10 220 80] >>',
]);
const annotationDoc = wasm.open(annotated, undefined);
expect(annotationDoc.pageAnnotationRectDifferences(0)[0] === null, 'initial RD is null');
const rd = wasm.open(
  annotationDoc.setAnnotationRectDifferences(0, 1, [1, 2, 3, 4]),
  undefined,
);
expect(
  rd.pageAnnotationRectDifferences(0)[1].join(',') === '1,2,3,4',
  'setAnnotationRectDifferences round-trip',
);
refuses(() => annotationDoc.setAnnotationRectDifferences(0, 1, [1, 2, 3]), 'RD needs four numbers');
const freeText = annotationDoc.freeTextAnnotations(0);
expect(
  freeText.length === 1 && freeText[0].contents === 'Note' && freeText[0].callout.length === 0,
  `freeTextAnnotations: ${JSON.stringify(freeText)}`,
);
const updated = wasm.open(
  annotationDoc.setFreeTextAnnotation(0, 0, {
    defaultAppearance: '/Helv 12 Tf 0 g',
    quadding: 1,
    intent: 'FreeTextCallout',
    callout: [10, 10, 60, 70],
  }),
  undefined,
);
const item = updated.freeTextAnnotations(0)[0];
expect(
  item &&
    item.defaultAppearance === '/Helv 12 Tf 0 g' &&
    item.quadding === 1 &&
    item.intent === 'FreeTextCallout' &&
    item.callout.length === 2 &&
    item.callout[1][0] === 60 &&
    item.callout[1][1] === 70,
  `setFreeTextAnnotation: ${JSON.stringify(item)}`,
);
refuses(
  () => annotationDoc.setFreeTextAnnotation(0, 1, { quadding: 1 }),
  'setFreeTextAnnotation refuses a non-FreeText annotation',
);
refuses(
  () => annotationDoc.setFreeTextAnnotation(0, 0, { quadding: 4 }),
  'FreeText quadding must be 0..=2',
);
