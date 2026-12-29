// Node-side tests for action /Next chains: reads and authoring.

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

const chainPdf = simplePdf([
  '<< /Type /Catalog /Pages 2 0 R /OpenAction 4 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [6 0 R] >>',
  '<< /S /URI /URI (https://open.test/) /Next 5 0 R >>',
  '<< /S /Named /N /NextPage >>',
  '<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /URI /URI (https://link.test/) /Next [5 0 R] >> >>',
]);
const formPdf = simplePdf([
  '<< /Type /Catalog /Pages 2 0 R /AcroForm 4 0 R >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>',
  '<< /Fields [5 0 R] >>',
  '<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /Rect [10 10 50 20] /P 3 0 R >>',
]);

const chainDoc = wasm.open(chainPdf, undefined);
const open = chainDoc.openAction();
expect(
  open &&
    open.action === 'uri' &&
    open.target === 'https://open.test/' &&
    Array.isArray(open.next) &&
    open.next.length === 1 &&
    open.next[0].action === 'named' &&
    open.next[0].name === 'NextPage',
  `openAction next: ${JSON.stringify(open)}`,
);
const link = chainDoc.links(0)[0];
expect(
  link &&
    link.action === 'uri' &&
    link.target === 'https://link.test/' &&
    Array.isArray(link.next) &&
    link.next.length === 1 &&
    link.next[0].name === 'NextPage',
  `links next: ${JSON.stringify(link)}`,
);

const form = wasm.open(formPdf, undefined);
const acted = wasm.open(
  form.setFieldAction('Name', {
    action: 'uri',
    target: 'https://field.test/',
    next: [
      { action: 'named', name: 'FirstPage' },
      { action: 'uri', target: 'https://two.test/', next: { action: 'named', name: 'LastPage' } },
    ],
  }),
  undefined,
);
const fieldAction = acted.formFieldAction('Name');
expect(
  fieldAction &&
    fieldAction.next.length === 2 &&
    fieldAction.next[0].name === 'FirstPage' &&
    fieldAction.next[1].next[0].name === 'LastPage',
  `field action next: ${JSON.stringify(fieldAction)}`,
);
refuses(
  () =>
    form.setFieldAction('Name', {
      action: 'uri',
      target: 'https://bad.test/',
      next: { action: 'other', target: 'x' },
    }),
  'unsupported next action is refused',
);

const outlined = wasm.open(
  form.setOutlines([
    {
      title: 'Chain',
      action: {
        action: 'uri',
        target: 'https://outline.test/',
        next: { action: 'named', name: 'LastPage' },
      },
    },
  ]),
  undefined,
);
const item = outlined.outlines()[0];
expect(
  item.action.next.length === 1 && item.action.next[0].name === 'LastPage',
  `outline action next: ${JSON.stringify(item)}`,
);

console.log('action-next: all checks passed');
