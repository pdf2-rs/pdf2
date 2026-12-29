// Node-side tests for wave 17 document organization: document parts,
// article threads, optional content groups and named configurations.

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
    '<< /Type /Catalog /Pages 2 0 R /OCProperties 6 0 R >>',
    '<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>',
    '<< /Type /OCG /Name (Existing) >>',
    '<< /OCGs [5 0 R] /D << /BaseState /ON /ON [5 0 R] >> >>',
  ]);
}

const doc = wasm.open(fixture(), undefined);
expect(doc.documentParts().length === 0, 'no parts initially');
expect(doc.articleThreads().length === 0, 'no threads initially');
expect(doc.optionalContentConfigurations().length === 0, 'no configs initially');
expect(doc.optionalContentSelectedConfiguration() === null, 'no selected config');

const withParts = wasm.open(
  doc.setDocumentParts([{ children: [{ children: [] }] }]),
  undefined,
);
const parts = withParts.documentParts();
expect(parts.length === 3, `setDocumentParts: ${JSON.stringify(parts)}`);
expect(parts[0].children.length === 1, 'root has one child');
expect(parts[1].children.length === 1, 'middle has one child');
expect(parts[2].parent === parts[1].id, 'grandchild points at its parent');
expect(wasm.open(withParts.clearDocumentParts(), undefined).documentParts().length === 0, 'clearDocumentParts');

const threads = [
  {
    title: 'Story',
    author: 'Writer',
    beads: [
      { page: 0, rect: [10, 10, 100, 100] },
      { page: 1, rect: [20, 20, 80, 80] },
    ],
  },
];
const withThreads = wasm.open(doc.setArticleThreads(threads), undefined);
const readThreads = withThreads.articleThreads();
expect(
  readThreads.length === 1 &&
    readThreads[0].title === 'Story' &&
    readThreads[0].author === 'Writer' &&
    readThreads[0].beads.length === 2 &&
    readThreads[0].beads[1].page === 1 &&
    readThreads[0].beads[1].rect[2] === 80,
  `setArticleThreads: ${JSON.stringify(readThreads)}`,
);
refuses(
  () => doc.setArticleThreads([{ title: 'Empty', beads: [] }]),
  'setArticleThreads refuses an empty thread',
);
refuses(
  () => doc.setArticleThreads([{ beads: [{ page: 9, rect: [0, 0, 1, 1] }] }]),
  'setArticleThreads refuses a page past the last page',
);
expect(wasm.open(withThreads.clearArticleThreads(), undefined).articleThreads().length === 0, 'clearArticleThreads');

const withGroup = wasm.open(
  doc.addOptionalContentGroup({ name: 'Layer A', intent: ['Design'], visible: false }),
  undefined,
);
let layers = withGroup.layers();
expect(layers.length === 2 && layers[1].name === 'Layer A', `addOptionalContentGroup: ${JSON.stringify(layers)}`);
expect(layers[1].intent[0] === 'Design' && !layers[1].visibleByDefault, 'Layer A intent and visibility');
const addedId = layers[1].id;
refuses(
  () => withGroup.addOptionalContentGroup({ name: 'Layer A' }),
  'addOptionalContentGroup refuses a duplicate name',
);
const updated = wasm.open(
  withGroup.updateOptionalContentGroup(addedId, { name: 'Layer A2', intent: ['View'], visible: true }),
  undefined,
);
layers = updated.layers();
expect(layers[1].name === 'Layer A2' && layers[1].visibleByDefault, `updateOptionalContentGroup: ${JSON.stringify(layers)}`);
expect(layers[1].usage === null, `a group without /Usage reports null: ${JSON.stringify(layers[1])}`);

const usageSpec = {
  viewState: 'OFF',
  printState: 'ON',
  exportState: 'OFF',
  creatorInfo: { creator: 'Author App', producer: 'PDF Maker', creationDate: 'D:20261229120000Z' },
  language: 'en-US',
  pageElement: 'Figure 1',
};
const withUsage = wasm.open(updated.setOptionalContentGroupUsage(addedId, usageSpec), undefined);
let layer = withUsage.layers().find((entry) => entry.id === addedId);
expect(
  layer &&
    layer.usage !== null &&
    layer.usage.viewState === 'OFF' &&
    layer.usage.printState === 'ON' &&
    layer.usage.exportState === 'OFF' &&
    layer.usage.creatorInfo.creator === 'Author App' &&
    layer.usage.creatorInfo.producer === 'PDF Maker' &&
    layer.usage.creatorInfo.creationDate === 'D:20261229120000Z' &&
    layer.usage.language === 'en-US' &&
    layer.usage.pageElement === 'Figure 1',
  `setOptionalContentGroupUsage: ${JSON.stringify(layer)}`,
);
expect(!layer.visibleByDefault, 'View OFF hides the group from the default configuration');
const clearedUsage = wasm.open(withUsage.setOptionalContentGroupUsage(addedId, null), undefined);
layer = clearedUsage.layers().find((entry) => entry.id === addedId);
expect(
  layer && layer.usage === null && layer.visibleByDefault,
  `clearOptionalContentGroupUsage: ${JSON.stringify(layer)}`,
);
refuses(
  () => updated.setOptionalContentGroupUsage(addedId, { viewState: 'MAYBE' }),
  'setOptionalContentGroupUsage refuses an unknown state',
);
refuses(
  () => updated.setOptionalContentGroupUsage('99 0', { viewState: 'ON' }),
  'setOptionalContentGroupUsage refuses an undeclared group',
);
refuses(
  () => updated.setOptionalContentGroupUsage(addedId, { creatorInfo: { creator: 'x'.repeat(5000) } }),
  'setOptionalContentGroupUsage refuses oversized text',
);

const withConfigs = wasm.open(
  updated.setOptionalContentConfigurations(
    [
      { name: 'Light', baseState: 'ON', on: ['5 0'], off: [addedId] },
      { name: 'Dark', baseState: 'OFF', on: [addedId], off: ['5 0'] },
    ],
    'Light',
  ),
  undefined,
);
const configs = withConfigs.optionalContentConfigurations();
expect(
  configs.length === 2 &&
    configs[0].name === 'Light' &&
    configs[0].baseState === 'ON' &&
    configs[0].off[0] === addedId &&
    configs[1].name === 'Dark' &&
    configs[0].listMode === 'AllPages' &&
    configs[0].order.length === 0,
  `setOptionalContentConfigurations: ${JSON.stringify(configs)}`,
);
expect(withConfigs.optionalContentSelectedConfiguration() === 'Light', 'selected configuration');
expect(withConfigs.layerConfiguration().baseState === 'ON', 'selected configuration drives layerConfiguration');
refuses(
  () => updated.setOptionalContentConfigurations([{ name: 'Bad', on: ['99 0'] }], null),
  'setOptionalContentConfigurations refuses an undeclared group',
);
const withLayout = wasm.open(
  updated.setOptionalContentConfigurations(
    [
      {
        name: 'Layout',
        baseState: 'ON',
        on: ['5 0'],
        off: [],
        order: [[['5 0']], addedId],
        rbgroups: [[addedId, '5 0']],
        locked: ['5 0'],
        listMode: 'VisiblePages',
      },
    ],
    null,
  ),
  undefined,
);
const layoutConfigs = withLayout.optionalContentConfigurations();
expect(
  layoutConfigs.length === 1 &&
    layoutConfigs[0].name === 'Layout' &&
    layoutConfigs[0].on[0] === '5 0' &&
    layoutConfigs[0].order.length === 2 &&
    layoutConfigs[0].order[0][0][0] === '5 0' &&
    layoutConfigs[0].order[1] === addedId &&
    layoutConfigs[0].rbgroups[0][0] === addedId &&
    layoutConfigs[0].locked[0] === '5 0' &&
    layoutConfigs[0].listMode === 'VisiblePages',
  `setOptionalContentConfigurations layout: ${JSON.stringify(layoutConfigs)}`,
);
refuses(
  () =>
    updated.setOptionalContentConfigurations(
      [{ name: 'Bad', on: ['5 0'], listMode: 'Odd' }],
      null,
    ),
  'setOptionalContentConfigurations refuses an unknown listMode',
);
refuses(
  () =>
    updated.setOptionalContentConfigurations(
      [{ name: 'Bad', on: ['5 0'], locked: ['5 0', '5 0'] }],
      null,
    ),
  'setOptionalContentConfigurations refuses duplicate locked ids',
);
refuses(
  () =>
    updated.setOptionalContentConfigurations(
      [{ name: 'Bad', on: ['5 0'], order: ['5 0', ['5 0']] }],
      null,
    ),
  'setOptionalContentConfigurations refuses duplicate order ids',
);
refuses(
  () =>
    updated.setOptionalContentConfigurations(
      [{ name: 'Bad', on: ['5 0'], rbgroups: [[addedId], [addedId]] }],
      null,
    ),
  'setOptionalContentConfigurations refuses overlapping radio groups',
);
refuses(
  () =>
    updated.setOptionalContentConfigurations(
      [{ name: 'Bad', on: ['5 0'], locked: ['99 0'] }],
      null,
    ),
  'setOptionalContentConfigurations refuses an undeclared layout group',
);
expect(
  wasm.open(withConfigs.clearOptionalContentConfigurations(), undefined).optionalContentConfigurations().length === 0,
  'clearOptionalContentConfigurations',
);
const removed = wasm.open(updated.removeOptionalContentGroup(addedId), undefined);
expect(removed.layers().length === 1, 'removeOptionalContentGroup removes the group');
