// Node-side tests for form metadata, transition effects, page groups,
// additional actions and collection read models.

import { createRequire } from 'node:module';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const require = createRequire(import.meta.url);
const wasm = require(join(here, 'pkg-node', 'pdf2_wasm.js'));
const fixtures = join(here, '..', '..', 'tests', 'fixtures');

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

// Form field metadata editing on the forms-fill fixture.
const form = wasm.open(readFileSync(join(fixtures, 'forms-fill.pdf')), undefined);
const tip = form.setFieldTooltip('Name.First', 'Your name');
const mapped = wasm.open(tip, undefined).setFieldMappingName('Name.First', 'name_map');
const rich = wasm.open(mapped, undefined).setFieldRichText('Name.First', 'rich');
const styled = wasm.open(rich, undefined).setFieldDefaultStyle('Name.First', 'Helvetica 12');
const metadata = wasm.open(styled, undefined).formFieldMetadata();
const name = metadata.find((field) => field.name === 'Name.First');
expect(
  name &&
    name.tooltip === 'Your name' &&
    name.mappingName === 'name_map' &&
    name.richTextValue === 'rich' &&
    name.defaultStyle === 'Helvetica 12',
  `form metadata round-trip: ${JSON.stringify(name)}`,
);
const clearedTip = wasm.open(styled, undefined).setFieldTooltip('Name.First', null);
const clearedName = wasm
  .open(clearedTip, undefined)
  .formFieldMetadata()
  .find((field) => field.name === 'Name.First');
expect(clearedName.tooltip === null, 'setFieldTooltip(null) clears /TU');
refuses(() => form.setFieldTooltip('Missing', 'x'), 'setFieldTooltip refuses an unknown field');

// Page groups and transition effects through PdfBuilder and PdfDocument.
const builder = new wasm.PdfBuilder();
builder.addPage();
builder.addPage();
builder.setPageTransition(0, 'Split', 1.5);
builder.setPageTransitionEffect(0, 'V', 'O', 90);
builder.setPageGroup(0, { colorSpace: 'DeviceRGB', isolated: true, knockout: false });
const built = wasm.open(builder.save(), undefined);
const transition = built.pageTransition(0);
expect(
  transition &&
    transition.style === 'Split' &&
    transition.dimension === 'V' &&
    transition.motion === 'O' &&
    transition.direction === '90',
  `transition effect round-trip: ${JSON.stringify(transition)}`,
);
const group = built.pageGroup(0);
expect(
  group &&
    group.colorSpace === 'DeviceRGB' &&
    group.isolated === true &&
    group.knockout === false,
  `page group round-trip: ${JSON.stringify(group)}`,
);
refuses(() => builder.setPageGroup(0, { bogus: true }), 'setPageGroup refuses an unknown field');
refuses(
  () => builder.setPageTransitionEffect(1, 'H', undefined, undefined),
  'setPageTransitionEffect refuses a page without /Trans',
);

const editedGroup = wasm.open(
  built.setPageGroup(0, { colorSpace: 'DeviceGray', knockout: true }),
  undefined,
);
expect(
  editedGroup.pageGroup(0).colorSpace === 'DeviceGray' && editedGroup.pageGroup(0).knockout === true,
  'setPageGroup edits an opened document',
);
expect(
  wasm.open(editedGroup.clearPageGroup(0), undefined).pageGroup(0) === null,
  'clearPageGroup removes the group',
);
const editedEffect = wasm.open(
  built.setPageTransitionEffect(0, 'H', undefined, 270),
  undefined,
);
expect(
  editedEffect.pageTransition(0).dimension === 'H' &&
    editedEffect.pageTransition(0).motion === null &&
    editedEffect.pageTransition(0).direction === '270',
  'setPageTransitionEffect updates an opened document',
);

// Additional actions and collection dictionaries.
const read = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /Collection << /View /T /Sort << /S /name /A false >> /Schema << /name << /Subtype /S /Order 0 /ReadOnly true >> >> >> /AA << /WC << /S /URI /URI (https://example.org/) >> >> >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /AA << /O << /S /Named /N /NextPage >> >> >>',
  ]),
  undefined,
);
const catalogActions = read.catalogAdditionalActions();
expect(
  catalogActions &&
    catalogActions.willClose &&
    catalogActions.willClose.action === 'uri' &&
    catalogActions.willClose.target === 'https://example.org/' &&
    catalogActions.willSave === null,
  `catalog additional actions: ${JSON.stringify(catalogActions)}`,
);
const pageActions = read.pageAdditionalActions(0);
expect(
  pageActions && pageActions.open.action === 'named' && pageActions.open.target === 'NextPage',
  `page additional actions: ${JSON.stringify(pageActions)}`,
);
const collection = read.collection();
expect(
  collection &&
    collection.view === 'T' &&
    collection.sort.key === 'name' &&
    collection.sort.ascending === false &&
    collection.fields.length === 1 &&
    collection.fields[0].name === 'name' &&
    collection.fields[0].subtype === 'S' &&
    collection.fields[0].readOnly === true,
  `collection read model: ${JSON.stringify(collection)}`,
);
expect(read.pageGroup(0) === null, 'a page without /Group returns null');

// Page viewports (/VP) through PdfBuilder and PdfDocument.
builder.setPageViewports(0, [
  {
    bbox: [10, 20, 110, 220],
    name: 'plot',
    measure: { subtype: 'RL', scaleRatio: '1:50' },
    ptData: { Type: 'PtData', Custom: 42 },
  },
  {
    bbox: [0, 0, 100, 100],
    geospatial: { gcs: { type: 'GEOGCS', epsg: 4326, wkt: 'WGS 84' }, gpts: [1, 2] },
  },
]);
const builtViewports = wasm.open(builder.save(), undefined);
const viewports = builtViewports.pageViewports(0);
expect(Array.isArray(viewports) && viewports.length === 2, `page viewports length: ${JSON.stringify(viewports)}`);
expect(
  viewports[0].bbox.length === 4 &&
    viewports[0].bbox[0] === 10 &&
    viewports[0].name === 'plot' &&
    viewports[0].measure.subtype === 'RL' &&
    viewports[0].measure.scaleRatio === '1:50' &&
    viewports[0].ptData.Custom === 42 &&
    viewports[0].geospatial === null,
  `rectilinear viewport: ${JSON.stringify(viewports[0])}`,
);
expect(
  viewports[1].name === null &&
    viewports[1].measure === null &&
    viewports[1].geospatial.gcs.epsg === 4326 &&
    viewports[1].geospatial.gpts.length === 2 &&
    viewports[1].ptData === null,
  `geospatial viewport: ${JSON.stringify(viewports[1])}`,
);
refuses(() => builder.setPageViewports(0, [{ name: 'missing bbox' }]), 'setPageViewports requires bbox');
refuses(
  () => builder.setPageViewports(0, [{ bbox: [0, 0, 1, 2], bogus: true }]),
  'setPageViewports refuses an unknown field',
);
refuses(
  () => builder.setPageViewports(0, [{ bbox: [0, 0, 1, NaN] }]),
  'setPageViewports refuses a non-finite bbox',
);
const editedViewports = wasm.open(
  builtViewports.setPageViewports(0, [{ bbox: [1, 2, 3, 4], name: 'updated' }]),
  undefined,
);
expect(
  editedViewports.pageViewports(0).length === 1 &&
    editedViewports.pageViewports(0)[0].name === 'updated',
  'setPageViewports edits an opened document',
);
expect(
  wasm.open(editedViewports.clearPageViewports(0), undefined).pageViewports(0).length === 0,
  'clearPageViewports removes /VP',
);
expect(
  builder.clearPageViewports(0) === undefined &&
    wasm.open(builder.save(), undefined).pageViewports(0).length === 0,
  'PdfBuilder.clearPageViewports removes /VP',
);

console.log('wave9 checks passed');
