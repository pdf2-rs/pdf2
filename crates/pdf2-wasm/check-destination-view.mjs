// Focused smoke test for exact destination view details in wasm output.
// Run via `node crates/pdf2-wasm/check.mjs` after wasm-bindgen has produced
// pkg-node, or via `cargo xtask wasm-package`.

import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const require = createRequire(import.meta.url);
const wasm = require(join(here, 'pkg-node', 'pdf2_wasm.js'));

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

function expect(condition, message) {
  if (!condition) throw new Error(message);
}

const views = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /Dests << /Start [3 0 R /FitBH null] >> /Outlines 4 0 R /OpenAction [3 0 R /XYZ 1 null 2] >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Annots [6 0 R 7 0 R] >>',
    '<< /Type /Outlines /First 5 0 R >>',
    '<< /Title (Book) /Dest [3 0 R /FitBH 42] >>',
    '<< /Type /Annot /Subtype /Link /Rect [0 0 5 5] /A << /S /GoTo /D [3 0 R /FitV 7] >> >>',
    '<< /Type /Annot /Subtype /Link /Rect [0 5 5 10] /A << /S /GoToR /F (other.pdf) /D [0 /FitR 1 2 3 4] >> >>',
  ]),
  undefined,
);
const named = views.namedDestinations();
expect(
  named.length === 1 &&
    named[0].view.form === 'FitBH' &&
    named[0].view.args.length === 1 &&
    named[0].view.args[0] === null,
  `named destination view: ${JSON.stringify(named)}`,
);
const outline = views.outlines();
expect(
  outline.length === 1 &&
    outline[0].view.form === 'FitBH' &&
    outline[0].view.args.length === 1 &&
    outline[0].view.args[0] === 42,
  `outline view: ${JSON.stringify(outline)}`,
);
const links = views.links(0);
expect(
  links.length === 2 &&
    links[0].view.form === 'FitV' &&
    links[0].view.args.join(',') === '7' &&
    links[1].view.form === 'FitR' &&
    links[1].view.args.join(',') === '1,2,3,4',
  `link views: ${JSON.stringify(links)}`,
);
const openAction = views.openAction();
expect(
  openAction.view.form === 'XYZ' &&
    openAction.view.args.length === 3 &&
    openAction.view.args[0] === 1 &&
    openAction.view.args[1] === null &&
    openAction.view.args[2] === 2,
  `open action view: ${JSON.stringify(openAction)}`,
);

const remoteOpen = wasm.open(
  simplePdf([
    '<< /Type /Catalog /Pages 2 0 R /OpenAction << /S /GoToR /F (remote.pdf) /D [0 /FitBV 9] >> >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>',
  ]),
  undefined,
);
const remoteAction = remoteOpen.openAction();
expect(
  remoteAction.view.form === 'FitBV' &&
    remoteAction.view.args.length === 1 &&
    remoteAction.view.args[0] === 9,
  `remote open action view: ${JSON.stringify(remoteAction)}`,
);
