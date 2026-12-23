// Node-side tests for wave 13 authoring: creating and removing form fields.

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

function plain() {
  return simplePdf([
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>',
  ]);
}

const doc = wasm.open(plain(), undefined);
expect(doc.formFields().length === 0, 'plain document has no fields');

// Text field.
const withText = wasm.open(
  doc.addTextField(0, {
    name: 'Name',
    rect: [10, 10, 110, 30],
    value: 'Hello',
    tooltip: 'Your name',
    multiline: true,
  }),
  undefined,
);
let fields = withText.formFields();
expect(
  fields.length === 1 &&
    fields[0].name === 'Name' &&
    fields[0].kind === 'Tx' &&
    fields[0].value === 'Hello' &&
    (fields[0].flags & (1 << 12)) !== 0,
  `addTextField: ${JSON.stringify(fields)}`,
);
refuses(
  () => withText.addTextField(0, { name: 'Name', rect: [0, 0, 10, 10] }),
  'addTextField refuses a duplicate field name',
);
refuses(
  () => doc.addTextField(0, { name: 'Bad', rect: [0, 0, 10, 10], maxLength: 0 }),
  'addTextField refuses a non-positive maxLength',
);

// Checkbox field.
const withCheckbox = wasm.open(
  withText.addCheckboxField(0, {
    name: 'Agree',
    rect: [120, 10, 140, 30],
    exportValue: 'Yes',
    checked: true,
  }),
  undefined,
);
const agree = withCheckbox.formFields().find((field) => field.name === 'Agree');
expect(agree && agree.kind === 'Btn' && agree.value === 'Yes', `addCheckboxField: ${JSON.stringify(agree)}`);
const unchecked = wasm.open(
  withCheckbox.setButton('Agree', 'Off'),
  undefined,
);
expect(
  unchecked.formFields().find((field) => field.name === 'Agree').value === 'Off',
  'setButton works on the authored checkbox',
);
refuses(
  () => doc.addCheckboxField(0, { name: 'Bad', rect: [0, 0, 10, 10], exportValue: 'Off' }),
  'addCheckboxField refuses the Off export state',
);

// Choice field.
const withChoice = wasm.open(
  withCheckbox.addChoiceField(0, {
    name: 'Pick',
    rect: [10, 70, 110, 90],
    options: ['A', { export: 'b', display: 'Beta' }],
    selected: ['b'],
    combo: true,
  }),
  undefined,
);
const pick = withChoice.formFields().find((field) => field.name === 'Pick');
expect(
  pick && pick.kind === 'Ch' && pick.value === 'b',
  `addChoiceField: ${JSON.stringify(pick)}`,
);
const choices = withChoice.fieldChoices('Pick');
expect(
  choices.length === 2 && choices[0].export === 'A' && choices[1].display === 'Beta',
  `fieldChoices on authored field: ${JSON.stringify(choices)}`,
);
refuses(
  () =>
    doc.addChoiceField(0, {
      name: 'Bad',
      rect: [0, 0, 10, 10],
      options: [],
    }),
  'addChoiceField refuses an empty option list',
);

// Radio group.
const withRadio = wasm.open(
  withChoice.addRadioGroup(0, {
    name: 'Color',
    options: [
      { rect: [10, 40, 30, 60], exportValue: 'Red' },
      { rect: [35, 40, 55, 60], exportValue: 'Blue' },
    ],
    selected: 'Blue',
  }),
  undefined,
);
const color = withRadio.formFields().find((field) => field.name === 'Color');
expect(
  color && color.kind === 'Btn' && color.value === 'Blue' && color.widgets.length === 2,
  `addRadioGroup: ${JSON.stringify(color)}`,
);
refuses(
  () =>
    doc.addRadioGroup(0, {
      name: 'Empty',
      options: [],
    }),
  'addRadioGroup refuses an empty option list',
);

// Removal unlinks fields and widgets.
const removed = wasm.open(withRadio.removeFormField('Pick'), undefined);
const names = removed.formFields().map((field) => field.name);
expect(
  names.length === 3 && !names.includes('Pick') && names.includes('Color'),
  `removeFormField: ${JSON.stringify(names)}`,
);
refuses(() => withRadio.removeFormField('Missing'), 'removeFormField refuses an unknown field');
