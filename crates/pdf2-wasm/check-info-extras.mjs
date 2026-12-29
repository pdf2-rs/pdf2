// Node-side tests for /Info /Trapped and custom string entries (§14.3.3).

import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const require = createRequire(import.meta.url);
const wasm = require(join(here, 'pkg-node', 'pdf2_wasm.js'));

function expect(condition, message) {
  if (!condition) throw new Error(message);
}

function throwIf(action, message) {
  try {
    action();
  } catch (error) {
    expect(error instanceof Error && error.message.length > 0, `${message}: keeps message`);
    return error;
  }
  throw new Error(`${message}: did not throw`);
}

function pdfWithInfo(info) {
  const objects = [
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [] /Count 0 >>',
    info,
  ];
  let out = '%PDF-2.0\n';
  const offsets = [];
  objects.forEach((body, index) => {
    offsets.push(out.length);
    out += `${index + 1} 0 obj\n${body}\nendobj\n`;
  });
  const xref = out.length;
  out += `xref\n0 ${objects.length + 1}\n0000000000 65535 f \n`;
  for (const offset of offsets) {
    out += `${String(offset).padStart(10, '0')} 00000 n \n`;
  }
  out += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R /Info 3 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return new TextEncoder().encode(out);
}

const source = wasm.open(
  pdfWithInfo('<< /Title (Hello) /Trapped /True /Custom (value) >>'),
  undefined,
);
const fields = source.infoFields();
expect(
  fields.title === 'Hello' && fields.trapped === 'True' && fields.entries.Custom === 'value',
  `infoFields exposes trapped and custom entries: ${JSON.stringify(fields)}`,
);
const extras = source.infoExtras();
expect(
  extras.trapped === 'True' && extras.entries.Custom === 'value',
  `infoExtras exposes trapped and custom entries: ${JSON.stringify(extras)}`,
);
const noInfo = wasm.open(
  new TextEncoder().encode(
    '%PDF-2.0\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\nxref\n0 3\n0000000000 65535 f \n0000000009 00000 n \n0000000058 00000 n \ntrailer\n<< /Size 3 /Root 1 0 R >>\nstartxref\n110\n%%EOF\n',
  ),
  undefined,
);
expect(noInfo.infoExtras() === null, 'infoExtras is null when /Info is absent');

const trappedChanged = wasm.open(source.setInfoTrapped('False'), undefined);
expect(
  trappedChanged.infoExtras().trapped === 'False' &&
    trappedChanged.infoExtras().entries.Custom === 'value' &&
    trappedChanged.infoFields().title === 'Hello',
  'setInfoTrapped preserves standard fields and custom entries',
);
const entryAdded = wasm.open(trappedChanged.setInfoEntry('Another', 'second'), undefined);
expect(
  entryAdded.infoExtras().entries.Another === 'second' &&
    entryAdded.infoExtras().entries.Custom === 'value',
  'setInfoEntry adds a custom string entry',
);
const entryRemoved = wasm.open(entryAdded.removeInfoEntry('Custom'), undefined);
expect(
  entryRemoved.infoExtras().entries.Custom === undefined &&
    entryRemoved.infoExtras().entries.Another === 'second',
  'removeInfoEntry removes one entry and preserves the rest',
);
const cleared = wasm.open(entryRemoved.setInfoTrapped(null), undefined);
expect(cleared.infoExtras().trapped === null, 'setInfoTrapped null clears /Trapped');
throwIf(() => source.setInfoTrapped('Maybe'), 'setInfoTrapped refuses an unknown name');
throwIf(() => source.setInfoEntry('Title', 'x'), 'setInfoEntry refuses a standard key');
throwIf(() => source.setInfoEntry('Custom', 'x'.repeat(4097)), 'setInfoEntry refuses a long value');
const malformed = wasm.open(pdfWithInfo('<< /Trapped /Maybe >>'), undefined);
throwIf(() => malformed.infoFields(), 'infoFields refuses an unknown /Trapped');
throwIf(() => malformed.infoExtras(), 'infoExtras refuses an unknown /Trapped');

const builder = new wasm.PdfBuilder();
builder.addPage();
builder.setInfoFields({ title: 'Built' });
builder.setInfoTrapped('Unknown');
builder.setInfoEntry('Custom', 'value');
const built = wasm.open(builder.save(), undefined);
expect(
  built.infoFields().title === 'Built' &&
    built.infoFields().trapped === 'Unknown' &&
    built.infoFields().entries.Custom === 'value',
  'PdfBuilder setInfoTrapped/setInfoEntry round-trip with standard fields',
);
builder.setInfoFields({ title: 'Updated' });
const updated = wasm.open(builder.save(), undefined);
expect(
  updated.infoFields().title === 'Updated' &&
    updated.infoFields().trapped === 'Unknown' &&
    updated.infoFields().entries.Custom === 'value',
  'PdfBuilder setInfoFields preserves trapped and custom entries',
);
builder.removeInfoEntry('Custom');
builder.setInfoTrapped(null);
const clearedBuild = wasm.open(builder.save(), undefined);
expect(
  clearedBuild.infoExtras().trapped === null &&
    Object.keys(clearedBuild.infoExtras().entries).length === 0,
  'PdfBuilder clears trapped and custom entries',
);
throwIf(() => builder.setInfoTrapped('Maybe'), 'PdfBuilder setInfoTrapped refuses an unknown name');
throwIf(() => builder.setInfoEntry('', 'x'), 'PdfBuilder setInfoEntry refuses an empty key');
