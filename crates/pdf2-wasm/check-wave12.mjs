// Node-side tests for wave 12 authoring: field /AA actions, /CO calculation
// order, widget /MK appearance characteristics and optional content defaults.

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

function fixture() {
  return simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /AcroForm 7 0 R /OCProperties 8 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [5 0 R 6 0 R] >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>',
    '<< /Type /Annot /Subtype /Widget /FT /Tx /T (A) /Rect [0 0 50 20] >>',
    '<< /Type /Annot /Subtype /Widget /FT /Tx /T (B) /Rect [0 40 50 60] >>',
    '<< /Fields [5 0 R 6 0 R] >>',
    '<< /OCGs [9 0 R 10 0 R] /D << /BaseState /ON /ON [9 0 R] /OFF [10 0 R] >> >>',
    '<< /Type /OCG /Name (Layer A) >>',
    '<< /Type /OCG /Name (Layer B) >>',
  ]);
}

const doc = wasm.open(fixture(), undefined);
expect(doc.fieldAdditionalActions('A') == null, 'initial field /AA is null');

// Field /AA actions.
const withActions = wasm.open(
  doc.setFieldAdditionalActions('A', {
    keystroke: { action: 'uri', target: 'https://example.com/k' },
    format: { action: 'named', name: 'Print' },
    calculate: { action: 'goto', page: 1, kind: 'fit' },
  }),
  undefined,
);
const readActions = withActions.fieldAdditionalActions('A');
expect(
  readActions &&
    readActions.keystroke.action === 'uri' &&
    readActions.keystroke.target === 'https://example.com/k' &&
    readActions.format.action === 'named' &&
    readActions.calculate.action === 'goto' &&
    readActions.calculate.page === 1 &&
    readActions.validate === null,
  `setFieldAdditionalActions round-trip: ${JSON.stringify(readActions)}`,
);
expect(withActions.fieldAdditionalActions('B') == null, 'other fields keep no /AA');
refuses(
  () => doc.setFieldAdditionalActions('A', { validate: { action: 'other', target: 'x' } }),
  'setFieldAdditionalActions refuses an unmodelled action',
);
refuses(
  () => doc.setFieldAdditionalActions('Missing', { format: { action: 'named', name: 'Print' } }),
  'setFieldAdditionalActions refuses an unknown field',
);
const clearedActions = wasm.open(withActions.clearFieldAdditionalActions('A'), undefined);
expect(clearedActions.fieldAdditionalActions('A') == null, 'clearFieldAdditionalActions removes /AA');

// AcroForm /CO calculation order.
expect(doc.formCalculationOrder().length === 0, 'initial calculation order is empty');
const withOrder = wasm.open(doc.setFormCalculationOrder(['B', 'A']), undefined);
const order = withOrder.formCalculationOrder();
expect(order.length === 2 && order[0] === 'B' && order[1] === 'A', `order: ${JSON.stringify(order)}`);
refuses(() => doc.setFormCalculationOrder(['A', 'A']), 'setFormCalculationOrder refuses duplicates');
refuses(() => doc.setFormCalculationOrder(['Missing']), 'setFormCalculationOrder refuses unknown fields');
const clearedOrder = wasm.open(withOrder.clearFormCalculationOrder(), undefined);
expect(clearedOrder.formCalculationOrder().length === 0, 'clearFormCalculationOrder removes /CO');

// Widget /MK appearance characteristics.
const initialAppearances = doc.formFieldAppearances();
expect(
  initialAppearances.length === 2 &&
    initialAppearances[0].name === 'A' &&
    initialAppearances[0].widgets[0].rotation === 0 &&
    initialAppearances[0].widgets[0].background === null,
  `initial appearances: ${JSON.stringify(initialAppearances)}`,
);
const withAppearance = wasm.open(
  doc.setFieldWidgetAppearance('A', 0, {
    background: [0.25, 0.5, 0.75],
    border: [0, 0, 1],
    rotation: 90,
    caption: 'Press',
  }),
  undefined,
);
const readAppearance = withAppearance.formFieldAppearances()[0].widgets[0];
expect(
  readAppearance.background.length === 3 &&
    readAppearance.background[0] === 0.25 &&
    readAppearance.border[2] === 1 &&
    readAppearance.rotation === 90 &&
    readAppearance.caption === 'Press',
  `setFieldWidgetAppearance round-trip: ${JSON.stringify(readAppearance)}`,
);
refuses(
  () => doc.setFieldWidgetAppearance('A', 0, { rotation: 45 }),
  'setFieldWidgetAppearance refuses an invalid rotation',
);
refuses(
  () => doc.setFieldWidgetAppearance('A', 0, { background: [0, 2, 0] }),
  'setFieldWidgetAppearance refuses out-of-range colours',
);
const clearedAppearance = wasm.open(withAppearance.clearFieldWidgetAppearance('A', 0), undefined);
expect(
  clearedAppearance.formFieldAppearances()[0].widgets[0].rotation === 0 &&
    clearedAppearance.formFieldAppearances()[0].widgets[0].caption === null,
  'clearFieldWidgetAppearance removes /MK',
);

// Optional content default configuration.
const initialLayers = doc.layers();
expect(
  initialLayers.length === 2 &&
    initialLayers[0].visibleByDefault === true &&
    initialLayers[1].visibleByDefault === false,
  `initial layers: ${JSON.stringify(initialLayers)}`,
);
const withLayers = wasm.open(
  doc.setOptionalContentDefault({ baseState: 'OFF', on: ['Layer B'], off: ['Layer A'] }),
  undefined,
);
const readLayers = withLayers.layers();
const config = withLayers.layerConfiguration();
expect(
  config.baseState === 'OFF' &&
    readLayers[0].visibleByDefault === false &&
    readLayers[1].visibleByDefault === true &&
    config.on.length === 1 &&
    config.off.length === 1,
  `setOptionalContentDefault round-trip: ${JSON.stringify(config)} ${JSON.stringify(readLayers)}`,
);
const layoutIds = withLayers.layers().map((layer) => layer.id);
const withDefaultLayout = wasm.open(
  doc.setOptionalContentDefault({
    baseState: 'ON',
    on: ['Layer B'],
    off: ['Layer A'],
    order: [['Layer B'], 'Layer A'],
    rbgroups: [['Layer A', 'Layer B']],
    locked: ['Layer A'],
    listMode: 'VisiblePages',
  }),
  undefined,
);
const layoutConfig = withDefaultLayout.layerConfiguration();
expect(
  layoutConfig.listMode === 'VisiblePages' &&
    layoutConfig.order.length === 2 &&
    Array.isArray(layoutConfig.order[0]) &&
    layoutConfig.order[0][0] === layoutIds[1] &&
    layoutConfig.order[1] === layoutIds[0] &&
    layoutConfig.rbgroups[0][0] === layoutIds[0] &&
    layoutConfig.rbgroups[0][1] === layoutIds[1] &&
    layoutConfig.locked[0] === layoutIds[0],
  `setOptionalContentDefault layout: ${JSON.stringify(layoutConfig)}`,
);
const preservedLayout = wasm.open(
  withDefaultLayout.setOptionalContentDefault({ baseState: 'OFF', on: ['Layer B'] }),
  undefined,
);
const preservedConfig = preservedLayout.layerConfiguration();
expect(
  preservedConfig.baseState === 'OFF' &&
    JSON.stringify(preservedConfig.order) === JSON.stringify(layoutConfig.order) &&
    preservedConfig.listMode === 'VisiblePages',
  `setOptionalContentDefault preserves omitted layout: ${JSON.stringify(preservedConfig)}`,
);
refuses(
  () => doc.setOptionalContentDefault({ on: ['Layer A'], off: ['Layer A'] }),
  'setOptionalContentDefault refuses an overlapping group',
);
refuses(
  () => doc.setOptionalContentDefault({ on: ['Missing'] }),
  'setOptionalContentDefault refuses an unknown group',
);
refuses(
  () => doc.setOptionalContentDefault({ on: ['Layer A'], listMode: 'Odd' }),
  'setOptionalContentDefault refuses an unknown listMode',
);
refuses(
  () => doc.setOptionalContentDefault({ on: ['Layer A'], order: ['Layer A', ['Layer A']] }),
  'setOptionalContentDefault refuses duplicate order ids',
);
refuses(
  () => doc.setOptionalContentDefault({ on: ['Layer A'], locked: ['Layer A', 'Layer A'] }),
  'setOptionalContentDefault refuses duplicate locked ids',
);
