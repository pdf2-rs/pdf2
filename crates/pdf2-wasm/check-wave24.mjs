// Node-side tests for wave 24: structured actions on form fields, links and
// outlines, form action dictionaries and /SetOCGState.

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

const ocgPdf = simplePdf([
  '<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [4 0 R 5 0 R] /D << /BaseState /ON >> >> >>',
  '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
  '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>',
  '<< /Type /OCG /Name (Marks) >>',
  '<< /Type /OCG /Name (Notes) >>',
]);

// Form field /A actions, including /SubmitForm with fields and flags.
const form = wasm.open(formPdf, undefined);
expect(form.formFieldAction('Name') == null, 'initial field action is null');
const acted = wasm.open(
  form.setFieldAction('Name', {
    action: 'submitform',
    file: 'https://example.com/form',
    fields: ['Name'],
    flags: 3,
  }),
  undefined,
);
const fieldAction = acted.formFieldAction('Name');
expect(
  fieldAction &&
    fieldAction.action === 'submitform' &&
    fieldAction.file === 'https://example.com/form' &&
    fieldAction.fields.length === 1 &&
    fieldAction.fields[0] === 'Name' &&
    fieldAction.flags === 3,
  `setFieldAction submitform: ${JSON.stringify(fieldAction)}`,
);
const cleared = wasm.open(acted.clearFieldAction('Name'), undefined);
expect(cleared.formFieldAction('Name') == null, 'clearFieldAction');
refuses(
  () => form.setFieldAction('Name', { action: 'submitform', file: 'https://example.com', flags: 4096 }),
  'reserved submit-form flag bit is refused',
);
refuses(
  () => form.setFieldAction('Name', { action: 'other', target: 'x' }),
  'unmodelled action is refused',
);

// Link annotation actions: /ResetForm, /ImportData and /SetOCGState.
const ocg = wasm.open(ocgPdf, undefined);
const linked = wasm.open(
  ocg.addLinkWithAction(0, [10, 10, 80, 30], {
    action: 'setocgstate',
    changes: [
      { state: 'on', group: '4 0' },
      { state: 'toggle', group: '5 0' },
    ],
    preserveRadioButtons: false,
  }),
  undefined,
);
const stateAction = linked.links(0)[0];
expect(
  stateAction.action === 'setocgstate' &&
    stateAction.changes.length === 2 &&
    stateAction.changes[0].state === 'on' &&
    stateAction.changes[0].group === '4 0' &&
    stateAction.changes[1].state === 'toggle' &&
    stateAction.preserveRadioButtons === false,
  `addLinkWithAction setocgstate: ${JSON.stringify(stateAction)}`,
);
const replaced = wasm.open(
  linked.setLinkAction(0, 0, {
    action: 'resetform',
    fields: ['Name'],
    flags: 1,
  }),
  undefined,
);
const resetAction = replaced.links(0)[0];
expect(
  resetAction.action === 'resetform' &&
    resetAction.fields[0] === 'Name' &&
    resetAction.flags === 1,
  `setLinkAction resetform: ${JSON.stringify(resetAction)}`,
);
const clearedLink = wasm.open(replaced.clearLinkAction(0, 0), undefined);
expect(clearedLink.links(0)[0].action === 'other', 'clearLinkAction removes the target');
refuses(
  () =>
    ocg.addLinkWithAction(0, [10, 10, 80, 30], {
      action: 'setocgstate',
      changes: [{ state: 'on', group: '99 0' }],
    }),
  'setocgstate refuses an undeclared group',
);

// Outline item actions through edits and the builder.
const outlined = wasm.open(
  form.setOutlines([
    {
      title: 'Data',
      action: { action: 'importdata', file: 'values.fdf' },
    },
    {
      title: 'Remote',
      action: {
        action: 'gotor',
        file: 'other.pdf',
        page: 2,
        kind: 'fit',
        newWindow: true,
      },
    },
  ]),
  undefined,
);
const items = outlined.outlines();
expect(
  items.length === 2 &&
    items[0].action.action === 'importdata' &&
    items[0].action.file === 'values.fdf' &&
    items[1].action.action === 'gotor' &&
    items[1].action.file === 'other.pdf' &&
    items[1].action.page === 2 &&
    items[1].action.newWindow === true,
  `setOutlines actions: ${JSON.stringify(items)}`,
);
refuses(
  () =>
    form.setOutlines([
      { title: 'Both', page: 1, action: { action: 'named', name: 'NextPage' } },
    ]),
  'an outline entry cannot carry both a destination and an action',
);

const builder = new wasm.PdfBuilder();
builder.addPage();
builder.setOutlines([
  { title: 'Submit', action: { action: 'submitform', target: 'https://example.com', flags: 1 } },
]);
const built = wasm.open(builder.save(), undefined);
const builtItem = built.outlines()[0];
expect(
  builtItem.action.action === 'submitform' &&
    builtItem.action.file === 'https://example.com' &&
    builtItem.action.flags === 1,
  `builder outline action: ${JSON.stringify(builtItem)}`,
);

console.log('wave24: all checks passed');
