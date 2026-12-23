// Node-side tests for wave 19: file-attachment and stamp annotations, form
// field rename and single named-destination authoring.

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
  const content = '0 1 0 rg 0 0 100 100 re f\n';
  return simplePdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>',
    `<< /Length ${content.length} >>\nstream\n${content}endstream`,
  ]);
}
function twoPages() {
  const first = '1 0 0 rg 0 0 100 100 re f\n';
  const second = '0 0 1 rg 0 0 100 100 re f\n';
  return simplePdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 4 0 R >>',
    `<< /Length ${first.length} >>\nstream\n${first}endstream`,
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Contents 6 0 R >>',
    `<< /Length ${second.length} >>\nstream\n${second}endstream`,
  ]);
}

const doc = wasm.open(pagePdf(), undefined);
const payload = new TextEncoder().encode('attached bytes');
const attached = wasm.open(
  doc.addFileAttachmentAnnotation(
    0,
    [10, 10, 40, 40],
    'payload.txt',
    payload,
    'Payload file',
    [0, 0, 1],
  ),
  undefined,
);
const annotations = attached.annotations(0);
expect(annotations.length === 1 && annotations[0].subtype === 'FileAttachment', 'attachment annotation');
expect(annotations[0].contents === 'Payload file', 'attachment contents');
const files = attached.fileAttachmentAnnotations(0);
expect(files.length === 1, 'one file attachment annotation');
expect(files[0].filename === 'payload.txt', 'file attachment filename');
expect(files[0].icon === 'Paperclip', 'file attachment icon');
expect(new TextDecoder().decode(files[0].data) === 'attached bytes', 'file attachment data');
refuses(
  () => doc.addFileAttachmentAnnotation(0, [10, 10, 10, 40], 'x.txt', payload, null, [0, 0, 0]),
  'addFileAttachmentAnnotation refuses an empty rectangle',
);
refuses(
  () => attached.addFileAttachmentAnnotation(0, [10, 10, 40, 40], 'payload.txt', payload, null, [0, 0, 0]),
  'addFileAttachmentAnnotation refuses a duplicate attachment name',
);

const stamped = wasm.open(
  doc.addStampAnnotation(0, [10, 20, 90, 50], 'Approved', 'Signed off', [0.8, 0, 0]),
  undefined,
);
const stampAnnotations = stamped.annotations(0);
expect(stampAnnotations.length === 1 && stampAnnotations[0].subtype === 'Stamp', 'stamp subtype');
expect(stampAnnotations[0].contents === 'Signed off', 'stamp contents');
refuses(
  () => doc.addStampAnnotation(0, [10, 20, 90, 50], '', null, [0.8, 0, 0]),
  'addStampAnnotation refuses an empty stamp name',
);

const formDoc = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
    '<< /Fields [5 0 R] >>',
    '<< /T /Agree /FT /Btn >>',
  ]),
  undefined,
);
const renamed = wasm.open(formDoc.renameFormField('Agree', 'Accept'), undefined);
const fields = renamed.formFields();
expect(fields.length === 1 && fields[0].name === 'Accept', 'renameFormField round-trip');
refuses(() => formDoc.renameFormField('Missing', 'Other'), 'renameFormField refuses unknown fields');
refuses(() => formDoc.renameFormField('Agree', 'A.B'), 'renameFormField refuses a dot in the new name');

const pages = wasm.open(twoPages(), undefined);
const withFirst = wasm.open(pages.setNamedDestination({ name: 'First', page: 1 }), undefined);
const withSecond = wasm.open(
  withFirst.setNamedDestination({ name: 'Second', destination: { page: 2, view: { kind: 'XYZ', left: 10, top: 20, zoom: 1.5 } } }),
  undefined,
);
const names = withSecond.namedDestinations().map((entry) => entry.name);
expect(names.join(',') === 'First,Second', `setNamedDestination: ${names}`);
const removed = wasm.open(withSecond.removeNamedDestination('First'), undefined);
const left = removed.namedDestinations().map((entry) => entry.name);
expect(left.join(',') === 'Second', `removeNamedDestination: ${left}`);
refuses(() => withSecond.removeNamedDestination('Missing'), 'removeNamedDestination refuses an unknown name');
