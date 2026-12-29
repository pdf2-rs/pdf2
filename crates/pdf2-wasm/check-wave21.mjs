// Node-side tests for wave 21 authoring: signature fields, annotation rotation
// and appearance characteristics, attachment parameters and outline colours.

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

const plain = simplePdf([
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>',
]);

// Signature field.
const doc = wasm.open(plain, undefined);
const signed = wasm.open(
  doc.addSignatureField(0, {
    name: 'Approval',
    rect: [10, 10, 150, 50],
    tooltip: 'Sign here',
    required: true,
  }),
  undefined,
);
const fields = signed.formFields();
expect(
  fields.length === 1 && fields[0].name === 'Approval' && fields[0].kind === 'Sig',
  `addSignatureField: ${JSON.stringify(fields)}`,
);
refuses(
  () => signed.addSignatureField(0, { name: 'Approval', rect: [10, 10, 50, 50] }),
  'addSignatureField refuses a duplicate name',
);
refuses(
  () => doc.addSignatureField(0, { name: 'Bad', rect: [10, 10, 10, 50] }),
  'addSignatureField refuses a degenerate rect',
);

// Annotation rotation and appearance characteristics.
const annotated = simplePdf([
  '<< /Type /Catalog /Pages 2 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [4 0 R] >>',
  '<< /Type /Annot /Subtype /FreeText /Rect [10 10 80 40] >>',
]);
const annotationDoc = wasm.open(annotated, undefined);
expect(annotationDoc.pageAnnotationRotations(0)[0] === null, 'initial rotation is null');
expect(annotationDoc.pageAnnotationAppearanceCharacteristics(0)[0] === null, 'initial MK is null');
const rotated = wasm.open(annotationDoc.setAnnotationRotation(0, 0, 90), undefined);
expect(rotated.pageAnnotationRotations(0)[0] === 90, 'setAnnotationRotation round-trip');
refuses(() => annotationDoc.setAnnotationRotation(0, 0, 45), 'rotation must be a multiple of 90');
const withAppearance = wasm.open(
  rotated.setAnnotationAppearanceCharacteristics(0, 0, {
    rotation: 270,
    borderColor: [1, 0, 0],
    backgroundColor: [0.5],
    caption: 'Note',
  }),
  undefined,
);
const appearance = withAppearance.pageAnnotationAppearanceCharacteristics(0)[0];
expect(
  appearance &&
    appearance.rotation === 270 &&
    appearance.borderColor.length === 3 &&
    appearance.borderColor[0] === 1 &&
    appearance.backgroundColor.length === 1 &&
    appearance.caption === 'Note',
  `setAnnotationAppearanceCharacteristics: ${JSON.stringify(appearance)}`,
);
const cleared = wasm.open(
  withAppearance.setAnnotationAppearanceCharacteristics(0, 0, null),
  undefined,
);
expect(cleared.pageAnnotationAppearanceCharacteristics(0)[0] === null, 'clears MK');
expect(
  wasm.open(withAppearance.setAnnotationRotation(0, 0, null), undefined)
    .pageAnnotationRotations(0)[0] === null,
  'clears rotation',
);

// Attachment parameters.
const attached = simplePdf([
  '<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles 6 0 R >> >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>',
  '<< /Type /Filespec /F (a.txt) /UF (a.txt) /EF << /F 5 0 R >> >>',
  '<< /Type /EmbeddedFile /Length 5 >>\nstream\nhello\nendstream',
  '<< /Names [(a.txt) 4 0 R] >>',
]);
const attachmentDoc = wasm.open(attached, undefined);
const initial = attachmentDoc.attachmentParameters('a.txt');
expect(initial && initial.subtype === null && initial.size === null, 'initial attachment params');
expect(attachmentDoc.attachmentParameters('missing') === null, 'missing attachment is null');
const withParams = wasm.open(
  attachmentDoc.setAttachmentParameters('a.txt', {
    subtype: 'text/plain',
    size: 5,
    creationDate: 'D:20260102030405Z',
    checksum: 'abcd',
  }),
  undefined,
);
const parameters = withParams.attachmentParameters('a.txt');
expect(
  parameters &&
    parameters.subtype === 'text/plain' &&
    parameters.size === 5 &&
    parameters.creationDate &&
    parameters.checksum.length === 4 &&
    parameters.checksum[0] === 97,
  `attachmentParameters: ${JSON.stringify(parameters)}`,
);
const md5Hello = [
  0x5d, 0x41, 0x40, 0x2a, 0xbc, 0x4b, 0x2a, 0x76, 0xb9, 0x71, 0x9d, 0x91, 0x10, 0x17, 0xc5,
  0x92,
];
const verifiedTampered = withParams.verifyAttachment('a.txt');
expect(
  verifiedTampered &&
    verifiedTampered.size === 5 &&
    verifiedTampered.computedSize === 5 &&
    verifiedTampered.sizeMatches === true &&
    verifiedTampered.checksumMatches === false &&
    verifiedTampered.computedChecksum.length === 16 &&
    verifiedTampered.computedChecksum.every((byte, index) => byte === md5Hello[index]),
  `verifyAttachment tampered: ${JSON.stringify(verifiedTampered)}`,
);
expect(
  withParams.verifyAttachment('missing') === null,
  'missing attachment verification is null',
);
const withDigest = wasm.open(
  attachmentDoc.setAttachmentParameters('a.txt', { size: 5, checksum: md5Hello }),
  undefined,
);
const verifiedMatch = withDigest.verifyAttachment('a.txt');
expect(
  verifiedMatch &&
    verifiedMatch.sizeMatches === true &&
    verifiedMatch.checksumMatches === true &&
    verifiedMatch.checksum.length === 16 &&
    verifiedMatch.checksum.every((byte, index) => byte === md5Hello[index]),
  `verifyAttachment match: ${JSON.stringify(verifiedMatch)}`,
);
refuses(
  () => attachmentDoc.setAttachmentParameters('a.txt', { size: -1 }),
  'negative attachment size is refused',
);
refuses(
  () => attachmentDoc.setAttachmentParameters('missing', { size: 1 }),
  'unknown attachment is refused',
);

// Annotation quad points.
const withQuads = wasm.open(
  annotationDoc.setAnnotationQuadPoints(0, 0, [
    [10, 40],
    [80, 40],
    [10, 10],
    [80, 10],
  ]),
  undefined,
);
const quads = withQuads.pageAnnotationDetails(0)[0].quadPoints;
expect(
  quads.length === 4 &&
    quads[0][0] === 10 &&
    quads[0][1] === 40 &&
    quads[3][0] === 80 &&
    quads[3][1] === 10,
  `setAnnotationQuadPoints: ${JSON.stringify(quads)}`,
);
refuses(
  () => annotationDoc.setAnnotationQuadPoints(0, 0, [[0, 0]]),
  'quad points need four corners per quad',
);
refuses(
  () => annotationDoc.setAnnotationQuadPoints(0, 0, [[0, 0], [1, 1], [2, 2], [3, 3], [4, 4]]),
  'quad points need a multiple of four corners',
);
const clearedQuads = wasm.open(
  withQuads.setAnnotationQuadPoints(0, 0, null),
  undefined,
);
expect(
  clearedQuads.pageAnnotationDetails(0)[0].quadPoints.length === 0,
  'setAnnotationQuadPoints clears with null',
);
