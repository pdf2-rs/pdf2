// Node-side checks for FDF form-data export/import. Imported by check.mjs
// after pkg-node has been prepared.

import { createRequire } from 'node:module';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const fixtures = join(here, '..', '..', 'tests', 'fixtures');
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
function fdfBytes(fields) {
  return new TextEncoder().encode(
    `%FDF-1.2\n1 0 obj\n<< /FDF << /Fields [${fields}] >> >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n`,
  );
}

const form = wasm.open(readFileSync(join(fixtures, 'forms-fill.pdf')), undefined);
const filled = wasm.open(
  wasm.open(
    wasm.open(form.fillText('Name.First', 'Ada (L.) \\', true), undefined).setButton('Agree', 'On'),
    undefined,
  ).setChoice('Choice', 'alpha'),
  undefined,
);
const fdf = filled.exportFormDataFdf();
expect(fdf instanceof Uint8Array, 'exportFormDataFdf returns a Uint8Array');
const fdfText = new TextDecoder().decode(fdf);
expect(fdfText.startsWith('%FDF-1.2\n1 0 obj\n'), 'exportFormDataFdf starts with an FDF 1.2 header');
expect(fdfText.includes('/T (Name.First) /FT /Tx /V (Ada \\(L.\\) \\\\)'), 'FDF escapes parentheses and backslashes');
expect(fdfText.includes('/T (Agree) /FT /Btn /V /On'), 'FDF carries button states as names');
expect(fdfText.includes('/FT /Ch') && fdfText.includes('/I ['), 'FDF carries choice options and selected indices');

const imported = wasm.open(form.importFormDataFdf(fdf, undefined), undefined);
const importedFields = imported.formFields();
expect(
  importedFields.find((field) => field.name === 'Name.First')?.value === 'Ada (L.) \\',
  'importFormDataFdf applies escaped text values',
);
expect(importedFields.find((field) => field.name === 'Agree')?.value === 'On', 'importFormDataFdf applies button states');
expect(
  importedFields.find((field) => field.name === 'Choice')?.value === 'alpha',
  'importFormDataFdf applies choice selections',
);
const reexported = imported.exportFormDataFdf();
expect(
  reexported.length === fdf.length && reexported.every((byte, index) => byte === fdf[index]),
  'imported form data re-exports as identical FDF',
);

const indexed = wasm.open(
  form.importFormDataFdf(
    fdfBytes('<< /T (Choice) /FT /Ch /Opt [(alpha) [(Beta) (Beta)]] /I [1] >>'),
    undefined,
  ),
  undefined,
);
expect(
  indexed.formFields().find((field) => field.name === 'Choice')?.value === 'Beta',
  'importFormDataFdf resolves selected indices against /Opt',
);

refuses(() => form.importFormDataFdf(new TextEncoder().encode('%PDF-2.0\n')), 'importFormDataFdf refuses a bad header');
refuses(
  () => form.importFormDataFdf(fdfBytes('<< /T (Missing) /FT /Tx /V (x) >>'), undefined),
  'importFormDataFdf refuses unknown fields',
);
refuses(
  () => form.importFormDataFdf(fdfBytes('<< /T (Name.First) /FT /Tx /V (x) /Bogus 1 >>'), undefined),
  'importFormDataFdf refuses unknown keys',
);
refuses(
  () => form.importFormDataFdf(fdfBytes(`<< /T (Name.First) /FT /Tx /V (${'a'.repeat(4097)}) >>`), undefined),
  'importFormDataFdf refuses over-cap strings',
);
