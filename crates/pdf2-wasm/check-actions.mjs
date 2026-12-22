// Node-side API checks for link and OpenAction action types. Imported by
// check.mjs after pkg-node has been prepared.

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

function simplePdf(objects) {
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
  out += `trailer\n<< /Size ${objects.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return new TextEncoder().encode(out);
}

const doc = wasm.open(readFileSync(join(fixtures, 'actions.pdf')), undefined);
const openAction = doc.openAction();
expect(
  openAction !== null &&
    openAction.action === 'named' &&
    openAction.target === 'NextPage' &&
    openAction.name === 'NextPage',
  `openAction named fields: ${JSON.stringify(openAction)}`,
);
const links = doc.links(0);
expect(Array.isArray(links) && links.length === 5, `actions links count: ${links?.length}`);
expect(
  links[0].action === 'gotor' &&
    links[0].target === 'remote.pdf' &&
    links[0].file === 'remote.pdf' &&
    links[0].page === 3 &&
    links[0].kind === 'fitHorizontally' &&
    links[0].name === null &&
    links[0].newWindow === true &&
    links[0].contents === 'remote',
  `gotor fields: ${JSON.stringify(links[0])}`,
);
expect(
  links[1].action === 'launch' &&
    links[1].target === 'launch.bin' &&
    links[1].file === 'launch.bin' &&
    links[1].contents === 'launch',
  `launch fields: ${JSON.stringify(links[1])}`,
);
expect(
  links[2].action === 'thread' &&
    links[2].target === 'article.pdf' &&
    links[2].file === 'article.pdf' &&
    links[2].thread === 'thread-7' &&
    links[2].contents === 'thread',
  `thread fields: ${JSON.stringify(links[2])}`,
);
expect(
  links[3].action === 'hide' &&
    links[3].target === null &&
    JSON.stringify(links[3].fields) === '["Field.A","Field.B"]' &&
    links[3].hidden === false &&
    links[3].contents === 'fields',
  `hide fields: ${JSON.stringify(links[3])}`,
);
expect(
  links[4].action === 'named' &&
    links[4].target === 'LastPage' &&
    links[4].name === 'LastPage' &&
    links[4].contents === 'named',
  `named link fields: ${JSON.stringify(links[4])}`,
);
expect(doc.pageLinkOtherCount(0) === 5, `pageLinkOtherCount counts modelled non-GoTo/URI actions: ${doc.pageLinkOtherCount(0)}`);

const gotorOpen = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /OpenAction << /S /GoToR /F (remote.pdf) /D 4 >> >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>',
  ]),
  undefined,
);
const gotor = gotorOpen.openAction();
expect(
  gotor !== null &&
    gotor.action === 'gotor' &&
    gotor.file === 'remote.pdf' &&
    gotor.page === 5 &&
    gotor.kind === 'unknown' &&
    gotor.newWindow === false,
  `openAction gotor fields: ${JSON.stringify(gotor)}`,
);
