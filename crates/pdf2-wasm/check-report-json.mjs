// Focused smoke test for the renderer's unsupported-operator report.
//
// A reason is a PDF content-stream operator, and an operator may carry any
// regular byte: the control characters U+0001-U+0008, U+000B, U+000E-U+001F
// and U+007F are neither whitespace nor delimiters (src/lexer.rs), so the
// lexer keeps them in one token and the walker records the unknown operator.
// The report must stay valid JSON and round-trip the reason.
// Run after wasm-bindgen has produced pkg-node, or via `cargo xtask wasm-package`.

import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const pkgNode = join(here, 'pkg-node');
mkdirSync(pkgNode, { recursive: true });
writeFileSync(
  join(pkgNode, 'package.json'),
  JSON.stringify({ type: 'commonjs' }),
);
const require = createRequire(import.meta.url);
const wasm = require(join(pkgNode, 'pdf2_wasm.js'));
const fixtures = join(here, '..', '..', 'tests', 'fixtures');

function expect(condition, message) {
  if (!condition) {
    throw new Error(message);
  }
}

// One operator token of control bytes; text.pdf has one page, so the appended
// page is index 1.
const control = '\x01\x02\x08\x0b\x0e\x1f\x7f';
const document = wasm.open(
  wasm.open(readFileSync(join(fixtures, 'text.pdf')), undefined).addPage(control),
  undefined,
);
const raw = document.renderReport(1, 1);
expect(raw.includes('\\u0001'), 'renderReport escapes control bytes as \\uXXXX');
const report = JSON.parse(raw);
expect(report[control] === 1, 'renderReport round-trips a control-byte operator name');
