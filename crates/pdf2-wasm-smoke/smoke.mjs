// Smoke tests for the two wasm targets, run with plain Node (no bundler, no
// wasm-bindgen):
//
//   cargo build -p pdf2-wasm-smoke --release --target wasm32-unknown-unknown --lib
//   cargo build -p pdf2-wasm-smoke --release --target wasm32-wasip1 --bin pdf2-wasi-smoke
//   node crates/pdf2-wasm-smoke/smoke.mjs
//
// The first half drives the browser-target module through its C ABI; the second
// runs the WASI binary and checks what it prints.

import { closeSync, openSync, readFileSync, unlinkSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { gzipSync } from 'node:zlib';
import { WASI } from 'node:wasi';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

// Budgets are documented in docs/PERFORMANCE.md; change both together.
const FILES = {
  browser: 'target/wasm32-unknown-unknown/release/pdf2_wasm_smoke.wasm',
  wasi: 'target/wasm32-wasip1/release/pdf2-wasi-smoke.wasm',
};
// Raised on 2026-11-18 with the painted glyph boxes (`GlyphBox`): the trace
// machinery costs +1 015 gzip on the browser module and +1 097 on the WASI
// binary, and both were within a kilobyte of the budget it replaces.
// Raised on 2026-12-13 for the second CMap batch: `src/cmap.rs` ships
// `japan1_rksj_h.bin` and `japan1_78_rksj_h.bin` in the default build, so the
// browser module measured 176 255 gzip on the CI runner against the 170 KiB
// (174 080) budget. Both budgets step with headroom for the runner's larger
// measurements; the cause is recorded in docs/PERFORMANCE.md.
// Raised on 2026-12-13 for the fourth CMap batch: `src/cmap.rs` ships
// `japan1_83pv_rksj_h.bin` and `japan1_90pv_rksj_h.bin` in the default build, so
// the browser module measured 177 097 gzip locally. Both budgets step again with
// headroom for the runner's larger measurements; the cause is in
// docs/PERFORMANCE.md.
// Raised on 2026-12-13 for the fifth CMap batch: `src/cmap.rs` ships
// `japan1_78_h.bin` and `japan1_ext_h.bin` in the default build, so the browser
// module measured 181 585 gzip locally. Both budgets step again with headroom
// for the runner's larger measurements; the cause is in docs/PERFORMANCE.md.
// Raised on 2026-12-13 for the ninth CMap batch: `src/cmap.rs` ships four more
// Japan1 Shift-JIS tables in the default build, so the browser module measured
// 193 289 gzip locally. Both budgets step again with headroom for the runner's
// larger measurements; the cause is in docs/PERFORMANCE.md.
// Raised on 2026-12-13 for the tenth CMap batch: `src/cmap.rs` ships two more
// Japan1 tables (`Add-H`, `NWP-H`) in the default build, so the browser module
// measured 195 671 gzip locally. Both budgets step again with headroom for the
// runner's larger measurements; the cause is in docs/PERFORMANCE.md.
// Raised on 2026-12-13 for objective 5 (repair a damaged file): the scan-based
// recovery in `src/document.rs` adds the rebuild path to the default build, so
// the browser module measured 201 690 gzip locally and the runner 202 747. Both
// budgets step again with headroom for the runner's larger measurements; the
// cause is in docs/PERFORMANCE.md.
// Both raised on 2026-12-14 by the release profile (`lto = "thin"` in the root
// `Cargo.toml`): cross-crate inlining adds code that gzip does not recover, so
// the browser module measured 210 838 gzip (202 206 before) and the WASI binary
// 224 740 (217 585 with fat LTO, the variant the benchmark rejected). The
// shipped wasm is `wasm-opt`'d after this and stays far smaller than either.
// Cause in docs/PERFORMANCE.md.
// Raised again on 2026-12-14, by `fdeflate`: the zlib path of `flate_decode`
// (the `std` feature's decoder) decodes about twice as fast as `miniz_oxide`
// and its tables cost 10 484 gzip on the browser module and 8 791 on the WASI
// binary — 221 322 and 233 531 measured. That is the price of what a scanned
// page spends its time on; the budget steps to 220 KiB and 232 KiB. Cause in
// docs/PERFORMANCE.md.
// Raised on 2026-12-13 for objective 9 (tagged PDF): `src/structure.rs` walks
// the /StructTreeRoot into the default build, so the browser module measured
// 201 696 gzip locally and the runner 202 757. Both budgets step again with
// headroom for the runner's larger measurements; the cause is in
// docs/PERFORMANCE.md.
// Raised on 2026-12-14 for the algorithmic render pass: the streaming Flate
// row decoder, page/font/glyph caches and rasterizer scratch cost size — the
// browser module measured 224 211 gzip locally and 225 044 on the runner (under
// 220 KiB by only 236 bytes), the WASI binary 236 539 and 237 914 (over 232 KiB
// by 346). The work cut page 150 of the CUDA guide from 889 to 188 ms native;
// both budgets step to 225 KiB and 238 KiB, the runner's measurement plus ~5 KB.
// Raised on 2026-12-15 for `MutableDocument::remove_page`: the page-removal
// walk in `src/edit.rs` grew the browser module to 230 542 gzip on the runner,
// 142 bytes over the 225 KiB budget. The browser budget steps to 231 KiB;
// WASI stayed inside 238 KiB. Cause in docs/PERFORMANCE.md.
// Raised on 2026-12-19 for the 1.45 feature batch: the runner measured
// 234 797 browser / 248 288 WASI gzip, over the 231/242 KiB budgets. Budgets
// step to 240/250 KiB for the remaining readers; cause in docs/PERFORMANCE.md.
// Raised on 2026-12-20 for the 1.56 embedded-CMap parser: the runner measured
// 244 744 browser / 256 160 WASI; budgets step to 242/253 KiB with headroom.
// Raised on 2026-12-21 for the maintenance batch: vertical CMap extraction and
// filter-array capping measured 251 482 browser / 259 368 WASI; budgets step
// to 252/260 KiB with headroom.
// Raised on 2026-12-21 for per-stream /Crypt filters: combined local smoke
// measured 258 338 browser / 268 389 WASI; budgets step monotonically to
// 260/268 KiB with headroom (docs/PERFORMANCE.md).
// Raised on 2026-12-22 for the revision-6 pre-rotated AES T-tables: the CI
// runner measured 267 564 browser gzip (over the 260 KiB budget); local smoke
// measured 265 278 browser / 275 619 WASI. Budgets step to 268/276 KiB with
// headroom for the runner's larger compiler output (docs/PERFORMANCE.md).
// Raised on 2026-12-22 for bulk classic xref map construction: the CI runner
// measured 283 900 WASI gzip (over the 276 KiB budget by 1 276 B); local smoke
// measured 270 717 browser / 282 365 WASI. The WASI budget steps to 284 KiB
// with headroom; the browser budget stays 268 KiB (docs/PERFORMANCE.md).
// Raised on 2026-12-23 for the 1.68.2 release batch: local release gate smoke
// measured 276 614 browser / 288 522 WASI gzip, 2 182 bytes over the 268 KiB
// browser budget; budgets step to 276/292 KiB with headroom
// (docs/PERFORMANCE.md).
// Raised on 2026-12-23 for wave-11 perf PR #1338: CI measured 282 885 browser
// gzip on 1.68.2 main (261 bytes over 276 KiB) and 289 823 WASI; budgets step
// to 284/296 KiB with runner headroom (docs/PERFORMANCE.md).
// Raised on 2026-12-23 for wave-13 rendering PR #1391: CI measured 291 488
// browser gzip, 672 bytes over 284 KiB; the browser budget steps to 288 KiB
// (294 912) with runner headroom; WASI stays 296 KiB (docs/PERFORMANCE.md).
// Raised on 2026-12-23 for wave-17 perf PR #1418 and rendering PR #1419: the
// rebased PR #1419 CI measured 298 280 browser gzip over 288 KiB and 308 124
// WASI gzip over 300 KiB; the budgets step to 296 KiB (303 104) browser and
// 304 KiB (311 296) WASI with runner headroom (docs/PERFORMANCE.md).
// Raised on 2026-12-24 for wave-20 authoring PR #1476: CI measured 311 845
// WASI gzip over 304 KiB (311 296) while browser measured 302 147 gzip under
// 296 KiB; the WASI budget steps to 308 KiB (315 392) with runner headroom.
// Raised on 2026-12-24 for wave22 encoding CMap PR #1491: the rebased CI
// measured 304 741 browser gzip (1 637 bytes over 296 KiB/303 104) and
// 315 628 WASI gzip (236 bytes over 308 KiB/315 392); the budgets step to
// 300 KiB (307 200) browser and 312 KiB (319 488) WASI with runner headroom
// (docs/PERFORMANCE.md).
// Raised on 2026-12-25 for Type0 recovery on the maintained skrifa backend:
// the complete local matrix measured 378 917 browser and 386 976 WASI gzip.
// The budgets step to 380/392 KiB with runner headroom; npm and demo were
// measured in the same tree and remain within their existing package budgets.
// Raised on 2026-12-25 after indirect font dispatch PR #1575: the CI runner
// measured 391 250 browser gzip, 2 130 over the 380 KiB budget. The complete
// local matrix measured 378 512 browser, 385 710 WASI, 3 297 966 npm and
// 3 434 928 demo gzip. Browser steps to 392 KiB; other budgets are unchanged.
// Raised on 2026-12-25 after the maintenance batch through PR #1571: the CI
// runner measured 403 305 WASI gzip, 1 897 over the 392 KiB budget. The complete
// local matrix measured 387 656 browser, 394 849 WASI, 3 297 595 npm and
// 3 434 654 demo gzip. WASI steps to 400 KiB; other budgets are unchanged.
// Raised on 2026-12-29 for #1689 (canonical generation lookup table): CI
// measured 537 084 browser and 548 020 WASI gzip; browser steps to 530 KiB and
// WASI to 540 KiB with runner headroom (docs/PERFORMANCE.md).
const BUDGET_GZIP = {
  browser: 530 * 1024, // CI 537 084; headroom 5 636 B
  wasi: 540 * 1024, // CI 548 020; headroom 4 940 B
};


const here = dirname(fileURLToPath(import.meta.url));
const repo = join(here, '..', '..');
const fixture = join(repo, 'tests', 'fixtures', 'text.pdf');
const expected = 'Hello, PDF 2.0';

function checkSizes() {
  for (const [name, file] of Object.entries(FILES)) {
    const raw = readFileSync(join(repo, file));
    const compressed = gzipSync(raw, { level: 9 }).length;
    const budget = BUDGET_GZIP[name];
    console.log(
      `size ${name}: ${raw.length} bytes raw, ${compressed} gzip (budget ${budget})`,
    );
    if (compressed > budget) {
      throw new Error(
        `${name} wasm grew to ${compressed} gzip bytes, over the ${budget} budget`,
      );
    }
  }
}

function checkBrowserTarget() {
  const wasm = readFileSync(join(repo, FILES.browser));
  const bytes = readFileSync(fixture);
  const instance = new WebAssembly.Instance(new WebAssembly.Module(wasm));
  const exports = instance.exports;

  const pointer = exports.pdf2_input(bytes.length);
  new Uint8Array(exports.memory.buffer, pointer, bytes.length).set(bytes);

  const pages = exports.pdf2_pages(bytes.length);
  if (pages !== 1) {
    throw new Error(`browser target: expected 1 page, got ${pages}`);
  }

  const length = exports.pdf2_text(bytes.length);
  const text = new TextDecoder().decode(
    new Uint8Array(exports.memory.buffer, exports.pdf2_output_ptr(), length),
  );
  if (!text.includes(expected)) {
    throw new Error(`browser target: text ${JSON.stringify(text)}`);
  }
  console.log(`browser target: ${pages} page(s), ${JSON.stringify(text.trim())}`);
}

async function checkWasiTarget() {
  const wasm = readFileSync(join(repo, FILES.wasi));
  // Node's WASI takes file descriptors, not callbacks: capture stdout in a
  // temporary file and read it back afterwards.
  const capture = join(tmpdir(), `pdf2-wasi-smoke-${process.pid}.txt`);
  const fd = openSync(capture, 'w');
  try {
    const wasi = new WASI({
      version: 'preview1',
      args: ['pdf2-wasi-smoke', 'tests/fixtures/text.pdf'],
      env: {},
      preopens: { '.': repo },
      stdout: fd,
      stderr: fd,
    });
    const module = await WebAssembly.compile(wasm);
    const instance = await WebAssembly.instantiate(module, wasi.getImportObject());
    wasi.start(instance);
  } finally {
    closeSync(fd);
  }
  const printed = readFileSync(capture, 'utf8');
  unlinkSync(capture);

  if (!printed.includes('wasi: 1 page(s)')) {
    throw new Error(`wasi target: ${JSON.stringify(printed)}`);
  }
  if (!printed.includes(expected)) {
    throw new Error(`wasi target: ${JSON.stringify(printed)}`);
  }
  console.log(`wasi target: ${printed.trim().replaceAll('\n', ' | ')}`);
}

checkSizes();
checkBrowserTarget();
await checkWasiTarget();
