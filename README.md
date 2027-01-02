# pdf2 — PDF in Rust

[![CI](https://github.com/pdf2-rs/pdf2/actions/workflows/ci.yml/badge.svg)](https://github.com/pdf2-rs/pdf2/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/pdf2.svg)](https://crates.io/crates/pdf2)
[![docs.rs](https://docs.rs/pdf2/badge.svg)](https://docs.rs/pdf2)
[![npm](https://img.shields.io/npm/v/pdf2-wasm.svg)](https://www.npmjs.com/package/pdf2-wasm)

`pdf2` is a pure-Rust PDF engine for PDF 1.x and PDF 2.0 (ISO 32000-2). Read,
inspect, extract text, rasterise, edit and create documents with one document
model — in one Cargo workspace, with no C dependencies and no `unsafe`.

The repository ships the core library, the renderer, the CLI and the WebAssembly
package together. They share the same model, the same parser behaviour and one
workspace version; a fix to a font, a filter or a form rule reaches all of them.

- **Read**: classic cross-reference tables, `/Prev` chains, cross-reference
  streams, object streams, hybrid files and bounded repair of damaged files.
  Encryption revisions 2–6 (RC4, AES-128-CBC and AES-256-CBC) are read;
  strings, streams, object streams and metadata are decrypted transparently.
- **Inspect and extract**: pages and boxes, metadata, fonts, images,
  annotations, links, outlines, named destinations, attachments, optional
  content, tagged structure, form fields and text in reading order with spans
  and search. Simple fonts and composite `/ToUnicode` fonts are supported,
  including bundled CJK CMaps.
- **Render**: `pdf2-render` draws paths, curves, fills, strokes, clips,
  transforms, text, images, shadings, patterns, transparency and annotations
  from that same model. Unsupported content is reported by name, not silently
  painted wrong.
- **Edit**: `MutableDocument` opens an existing file, applies edits as an
  incremental update and preserves unknown objects and the base encryption
  handler. Forms (fill text, select choices, buttons, field flags and
  regenerated appearances), pages, boxes, rotation, metadata, outlines, named
  destinations, links, annotations and attachments are supported.
- **Write**: `DocumentBuilder` creates clean PDF 2.0 files from scratch with
  pages, plain Unicode text (bundled GNU Unifont Type 3 fallback covering the
  Unicode BMP), XMP metadata, outlines and other catalog features. Links,
  markup and shape annotations can be authored on `DocumentBuilder` as well as
  on `MutableDocument`, while new form fields and form appearances are authored
  with `MutableDocument`; non-Latin text in form fields, free text, stamps and
  push buttons uses the same embedded Unicode glyphs instead of mangling UTF-16
  bytes through WinAnsi.
- **Targets**: `pdf2` builds with `core` + `alloc` (`--no-default-features
  --features alloc`) and the browser package is published on npm as
  `pdf2-wasm`. CI enforces the package size budgets in
  [`docs/PERFORMANCE.md`](docs/PERFORMANCE.md).

The complete, clause-by-clause ledger of what is shipped, partial, scheduled or
deliberately refused is [`docs/FEATURES.md`](docs/FEATURES.md). Rendering
coverage is [`docs/RENDERING.md`](docs/RENDERING.md), corpus measurements are
[`docs/CORPUS.md`](docs/CORPUS.md), and benchmark method and budgets are
[`docs/PERFORMANCE.md`](docs/PERFORMANCE.md).

## Quick start

```sh
cargo add pdf2 pdf2-render    # library + renderer
cargo install pdf2-cli        # `pdf2` command
npm install pdf2-wasm         # browser package
```

Read and extract text:

```rust,no_run
use pdf2::Document;

fn main() -> Result<(), pdf2::Error> {
    let document = Document::open(std::fs::read("file.pdf")?)?;
    println!("PDF {} with {} page(s)", document.version(), document.page_count()?);
    for page in document.pages()? {
        println!("{}", document.extract_text(&page)?);
    }
    Ok(())
}
```

Fill a form field and save an incremental update:

```rust,no_run
use pdf2::{Document, MutableDocument};

fn main() -> Result<(), pdf2::Error> {
    let base = Document::open(std::fs::read("form.pdf")?)?;
    let mut edit = MutableDocument::new(base);
    edit.set_text("Name.First", "Ada", None)?;
    std::fs::write("filled.pdf", edit.save_incremental()?)?;
    Ok(())
}
```

Create a new PDF 2.0 file:

```rust,no_run
use pdf2::{Document, Rect};

fn main() -> Result<(), pdf2::Error> {
    let mut document = Document::new();
    document.add_page(
        Rect::new(0.0, 0.0, 612.0, 792.0),
        "BT /F1 24 Tf 72 700 Td (Hello from pdf2) Tj ET",
    );
    let bytes = document.save()?;
    std::fs::write("hello.pdf", bytes)?;
    Ok(())
}
```

Render a page with the workspace renderer:

```rust,ignore
use pdf2::Document;
use pdf2_render::{render_page_number, RenderOptions};

fn main() -> Result<(), pdf2::Error> {
    let document = Document::open(std::fs::read("page.pdf")?)?;
    let rendered = render_page_number(&document, 0, &RenderOptions::default())?;
    std::fs::write("page.png", pdf2_render::encode_png(&rendered.canvas))?;
    Ok(())
}
```

The browser package exposes the same operations through WebAssembly:

```js
import init, { open, PdfBuilder } from 'pdf2-wasm';

await init();
const bytes = new Uint8Array(await (await fetch('form.pdf')).arrayBuffer());
const doc = open(bytes);
console.log(doc.pageCount(), doc.text(0));
let edited = doc.fillText('Name.First', 'Ada');
edited = open(edited).setChoice('Choice', 'alpha');
const builder = new PdfBuilder();
builder.addPage(612, 792, 'BT /F1 24 Tf 72 700 Td (Hello) Tj ET');
const created = builder.save();
```

The [demo](https://pdf2-rs.github.io/pdf2/) runs the package entirely in the
browser: open a PDF, inspect and render it, edit AcroForm fields, and create a
new PDF with pages and form fields, then download the result. The bytes never
leave the page.

## Compared with

Checked 2026-12-24 against the public crate metadata and project documentation.
The feature ledger is [`docs/FEATURES.md`](docs/FEATURES.md); this table is a
shape comparison, not a claim that one engine is best at every job.

| | **pdf2 workspace** | [hayro](https://github.com/LaurenzV/hayro) | [pdfium-render](https://github.com/ajrcarey/pdfium-render) | [lopdf](https://github.com/J-F-Liu/lopdf) |
| --- | --- | --- | --- | --- |
| Shape | one workspace: read, extract, render, edit, author, CLI and wasm | read + render, plus page copies through `hayro-write` | Rust bindings around PDFium, Chromium's C++ PDF engine | edit and rewrite; no renderer or text extractor |
| PDF 1.x and 2.0 | yes | yes | yes | yes |
| Text extraction | built in: simple and composite fonts, `/ToUnicode`, bundled CJK CMaps, spans and search | not offered | yes, through PDFium | not offered |
| Rendering | `pdf2-render` in this workspace: paths, text/fonts, images, shadings, patterns, transparency, annotations; JPEG/CCITT default, JPEG 2000/JBIG2 feature-gated | yes, with a large visual suite | yes, mature Chromium-engine rendering | none |
| Edit an opened file | yes: incremental update preserving unknown objects and encryption; forms, pages, metadata, outlines, links, annotations, attachments | page copies only | yes | yes |
| Create from scratch | yes: `DocumentBuilder` writes PDF 2.0 with pages, metadata, outlines and catalog features | `hayro-write` page output | yes | yes |
| No C / no `unsafe` | yes / yes | yes / yes | no / no | yes / yes |
| `no_std` and wasm | yes for both; npm package is `pdf2-wasm` | no `no_std` claim | no | wasm-oriented features, not `no_std` |
| Licence | Unlicense OR MIT | Apache-2.0 | MIT OR Apache-2.0 | MIT |
| crates.io downloads (2026-12-24) | 6 135 (`pdf2` 1.80.1) | 9 498 276 (`hayro` 0.10.0) | 5 183 630 (`pdfium-render` 0.9.8) | 43 343 870 (`lopdf` 0.48.0) |

Choose by fit: hayro and pdfium are stronger choices when maximum rendering
coverage and production exposure are the only criteria; lopdf is the
established tool for low-level rewriting. Choose this workspace when you want
one Rust model for reading, text, rendering, incremental editing and creation —
including `no_std` and browser targets — without a C dependency. The gaps we
have not closed are tracked in [`docs/OBJECTIVES.md`](docs/OBJECTIVES.md).

## Limits

These are real limits, not surprises to discover in production:

- **PDF/A validation** is a CLI profile (`pdf2 check --profile ...`) over the
  clause set in [`docs/FEATURES.md`](docs/FEATURES.md), not a claim of complete
  PDF/A certification.
- **JavaScript and XFA** are not executed. Forms are read and edited as PDF
  objects; XFA-specific behaviour is out of scope.
- **Decoded stream budget**: one stream may decode to at most 256 MiB by
  default (`Document::set_decoded_limit` changes it). A 1 MiB file cannot
  expand without bound.
- **Rendering** follows [`docs/RENDERING.md`](docs/RENDERING.md): what is not
  drawn is reported by name in the render report. Image codecs: DCT and CCITT
  are on by default; JPEG 2000 and JBIG2 are cargo features (`jpx`, `jbig2`)
  and the demo enables them.
- **Text extraction** covers simple fonts and composite `/ToUnicode`/bundled
  CMap cases described in the ledger. An unknown CMap or missing font mapping
  is an error naming what is missing, not guessed text.
- **Unicode authoring** (`DocumentBuilder::add_text_page`, `TextLine`, and
  generated form/annotation appearances) draws BMP scripts with the bundled
  GNU Unifont table (OFL 1.1) as PDF Type 3 fonts with `/ToUnicode` and
  `/ActualText`; WinAnsi-only lines keep the built-in Helvetica face.
  Cyrillic, Greek, Chinese, Japanese, Korean, Arabic, Hebrew, Hindi and other
  BMP scripts render and extract without a caller-provided font. Arabic joining
  and basic RTL run reversal are included; scripts that need full OpenType
  shaping (for example Indic conjuncts) render their base letters and
  combining marks without a shaping engine, and the `no_std` build refuses
  Unicode authoring explicitly when the bundled table is not compiled in.
- **New encrypted documents** derive salts, the file key and per-payload IVs
  deterministically because the library has no random source; the same input,
  passwords and permissions save byte-identically. Existing encrypted documents
  keep their handler on incremental save.
- **Layout**: the `pdf2` crate is the core document model, parser and writer.
  `pdf2-render` is the rasteriser crate in the same workspace, `pdf2-cli` is
  the command-line tool and `pdf2-wasm` is the browser package. All use the
  same document model and ship under one workspace version.

## Workspace

| Member | What it is |
| --- | --- |
| [`pdf2`](.) | the root library: parser, object model, filters, text extraction, encryption, editing and writer |
| [`crates/pdf2-render`](crates/pdf2-render) | rasteriser and PNG encoder on the library's model |
| [`crates/pdf2-cli`](crates/pdf2-cli) | the `pdf2` command: inspect, extract, edit, author, validate |
| [`crates/pdf2-wasm`](crates/pdf2-wasm) | the `pdf2-wasm` npm package and browser demo |
| [`crates/pdf2-bench`](crates/pdf2-bench) | corpus and benchmark harness |
| [`crates/pdf2-oracle`](crates/pdf2-oracle) | independent-engine comparison harness |
| [`crates/xtask`](crates/xtask) | workspace chores (`cargo gate`, fixtures, package, demo) |

All published members carry the same version; `cargo run -q -p xtask -- versions`
checks it. `cargo gate --full` is the local equivalent of the CI matrix: format,
clippy, tests, `no_std`, wasm, docs, package checks and benchmark budgets.

## Command line

```sh
cargo install pdf2-cli
pdf2 info file.pdf                 # version, pages, encryption, metadata
pdf2 text file.pdf --all           # extracted text
pdf2 layers file.pdf --json        # optional-content groups and /Usage dictionaries
pdf2 check file.pdf                # decode and extract every page
pdf2 check file.pdf --profile pdfa-2b  # clause-based PDF/A checks
pdf2 fill form.pdf Name.First "Ada" --out filled.pdf
pdf2 export-form-data form.pdf --out values.json
pdf2 export-form-data form.pdf --format fdf --out values.fdf
pdf2 import-form-data form.pdf values.json --out filled.pdf
pdf2 import-form-data form.pdf values.fdf --format fdf --out filled.pdf
pdf2 set-choice form.pdf Choice alpha --out filled.pdf
pdf2 regenerate-form-appearances form.pdf --out filled.pdf
pdf2 attach file.pdf note.bin note.txt --out edited.pdf
pdf2 set-outlines file.pdf --outlines bookmarks.json --out edited.pdf
pdf2 add-page file.pdf --out edited.pdf
pdf2 add-image-page file.pdf --image scan.jpg --format jpeg --width 1600 --height 1200 --out edited.pdf
pdf2 page-thumbnail file.pdf --page 1 --out thumb.bin
```

Every command accepts `--password <pw>` for encrypted files; reading commands
accept `--json`; exit codes are 0 (ok), 1 (bad command line) and 2 (unreadable
file or malformed input). Editing commands write an incremental copy to
`--out`. [`crates/pdf2-cli/README.md`](crates/pdf2-cli/README.md) is the full
command reference.

## Performance

Corpus and wasm render wall times below were recorded by `scripts/release.sh`
from `pdf2-bench` and `crates/pdf2-wasm/bench.mjs`; method, budgets and
platform notes live in [`docs/PERFORMANCE.md`](docs/PERFORMANCE.md). Rows from
different hosts are not directly comparable. The scheduled report also runs in
CI and publishes to the `render-time-report` branch.

<!-- render-history:start -->

**Latest corpus render wall time: 468.0 ms** across 1779 pages (1.96.1 · 2027-01-02 · macos-aarch64).

_Measured on: localhost Darwin/arm64 Apple M3._

| Release / commit | Date | Platform | Host | Pages | Render time (ms) |
| --- | --- | --- | --- | ---: | ---: |
| 1.96.1 | 2027-01-02 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1779 | 468.0 |
| 1.96.0 | 2027-01-02 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1759 | 371.5 |
| 1.95.3 | 2027-01-02 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1743 | 397.6 |
| 1.95.2 | 2027-01-01 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1743 | 369.3 |
| 1.95.1 | 2027-01-01 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1743 | 368.8 |
| 1.95.0 | 2027-01-01 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1742 | 373.0 |
| 1.94.1 | 2027-01-01 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1742 | 373.0 |
| 1.94.0 | 2027-01-01 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1742 | 380.2 |
| 1.93.1 | 2027-01-01 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1742 | 380.4 |
| 1.93.0 | 2026-12-31 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1742 | 368.7 |
| 1.92.1 | 2026-12-31 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1742 | 387.6 |
| 1.92.0 | 2026-12-31 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1742 | 402.7 |
| 1.91.1 | 2026-12-31 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1742 | 394.3 |
| 1.91.0 | 2026-12-31 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1742 | 369.0 |
| 1.90.1 | 2026-12-31 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1742 | 384.8 |
| 1.90.0 | 2026-12-31 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1742 | 385.1 |
| 1.89.1 | 2026-12-31 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1742 | 386.1 |
| 1.89.0 | 2026-12-30 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1742 | 377.8 |
| 1.88.1 | 2026-12-30 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1742 | 370.1 |
| 1.88.0 | 2026-12-30 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1742 | 386.4 |

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Corpus total render wall time (ms)"
    x-axis [1.48.0, 1.48.1, 1.49.0, 1.49.1, 1.50.0, 1.50.1, 1.51.0, 1.51.1, 1.52.0, 1.52.1, 1.53.0, 1.53.1, 1.54.0, 1.54.1, 1.55.0, 1.55.1, 1.55.2, 1.56.0, 1.56.1, 1.56.2, 1.57.0, 1.57.1, 1.57.2, 1.58.0, 1.59.0, 1.59.1, 1.60.0, 1.60.1, 1.60.2, 1.61.0, 1.61.1, 1.61.2, 1.62.0, 1.62.1, 1.62.2, 1.63.0, 1.63.1, 1.63.2, 1.64.0, 1.64.1, 1.64.2, 1.64.3, 1.64.4, 1.64.5, 1.65.0, 1.65.1, 1.65.2, 1.66.0, 1.66.1, 1.66.2, 1.67.0, 1.67.1, 1.67.2, 1.68.0, 1.68.1, 1.68.2, 1.69.0, 1.69.1, 1.69.2, 1.70.0, 1.70.1, 1.70.2, 1.70.3, 1.71.0, 1.71.1, 1.71.2, 1.72.0, 1.72.1, 1.72.2, 1.73.0, 1.74.0, 1.74.1, 1.75.0, 1.75.1, 1.76.0, 1.76.1, 1.77.0, 1.77.1, 1.78.0, 1.78.1, 1.79.0, 1.79.1, 1.80.0, 1.80.1, 1.82.1, 1.83.0, 1.83.1, 1.84.0, 1.84.1, 1.85.0, 1.85.1, 1.86.0, 1.86.1, 1.87.0, 1.87.1, 1.88.0, 1.88.1, 1.89.0, 1.89.1, 1.90.0, 1.90.1, 1.91.0, 1.91.1, 1.92.0, 1.92.1, 1.93.0, 1.93.1, 1.94.0, 1.94.1, 1.95.0, 1.95.1, 1.95.2, 1.95.3, 1.96.0, 1.96.1]
    y-axis "Render time (ms)" 0 --> 5000
    line [3366.1, 3444.9, 969.1, 966.8, 668.2, 638.1, 641.7, 642.1, 644.9, 639.2, 654.5, 649.5, 640.6, 403.1, 395.8, 319.0, 275.1, 234.5, 201.2, 169.8, 112.1, 97.7, 93.1, 91.9, 90.9, 88.3, 89.9, 80.1, 77.5, 78.0, 74.4, 73.9, 67.5, 61.8, 60.2, 61.8, 58.2, 53.8, 55.2, 54.8, 54.6, 52.7, 52.4, 53.3, 53.9, 118.6, 51.0, 52.3, 51.7, 52.6, 52.4, 52.3, 49.7, 49.9, 49.5, 48.7, 48.6, 48.5, 47.9, 47.4, 47.1, 47.9, 47.5, 48.3, 47.0, 46.6, 46.2, 45.3, 45.5, 45.1, 45.9, 46.0, 45.4, 46.1, 46.6, 45.4, 45.6, 45.8, 45.2, 45.9, 49.4, 44.5, 44.5, 44.7, 384.1, 374.7, 373.3, 379.0, 379.6, 369.6, 373.7, 378.1, 371.9, 397.4, 384.3, 386.4, 370.1, 377.8, 386.1, 385.1, 384.8, 369.0, 394.3, 402.7, 387.6, 368.7, 380.4, 380.2, 373.0, 373.0, 368.8, 369.3, 397.6, 371.5, 468.0]
```

Full counter-aware history: [`docs/render-time-history.json`](docs/render-time-history.json) · report: [`docs/render-time-report.md`](docs/render-time-report.md) · graph: [`docs/render-time.svg`](docs/render-time.svg)

<!-- render-history:end -->

<!-- wasm-render-history:start -->

**Latest wasm render wall time: 783.6 ms** across 480 pages (1.96.1 · 2027-01-02 · macos-aarch64; Node v26.15.1; wasm 10091.6 KiB raw / 3724.0 KiB gzip; load 7.59 ms).

_Measured on: localhost Darwin/arm64 Apple M3._

| Release / commit | Date | Platform | Host | Pages | Load (ms) | Wasm gzip (B) | Render time (ms) |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: |
| 1.96.1 | 2027-01-02 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 480 | 7.6 | 3813393 | 783.6 |
| 1.96.0 | 2027-01-02 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 460 | 7.4 | 3810913 | 772.1 |
| 1.95.3 | 2027-01-02 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 444 | 7.4 | 3808682 | 784.2 |
| 1.95.2 | 2027-01-01 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 444 | 6.9 | 3807243 | 780.8 |
| 1.95.1 | 2027-01-01 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 444 | 6.8 | 3806916 | 786.4 |
| 1.95.0 | 2027-01-01 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 443 | 7.1 | 3780253 | 765.2 |
| 1.94.1 | 2027-01-01 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 443 | 8.9 | 3775596 | 768.6 |
| 1.94.0 | 2027-01-01 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 443 | 8.8 | 3765531 | 790.9 |
| 1.93.1 | 2027-01-01 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 443 | 6.9 | 3760034 | 795.3 |
| 1.93.0 | 2026-12-31 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 443 | 6.5 | 3760533 | 773.3 |
| 1.92.1 | 2026-12-31 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 443 | 6.9 | 3754881 | 796.0 |
| 1.92.0 | 2026-12-31 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 443 | 7.2 | 3753737 | 788.6 |
| 1.91.1 | 2026-12-31 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 443 | 7.6 | 3752890 | 785.9 |
| 1.91.0 | 2026-12-31 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 443 | 6.9 | 3754250 | 776.3 |
| 1.90.1 | 2026-12-31 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 443 | 6.9 | 3749319 | 776.6 |
| 1.90.0 | 2026-12-31 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 443 | 6.7 | 3749690 | 778.7 |
| 1.89.1 | 2026-12-31 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 443 | 6.7 | 3762406 | 778.4 |
| 1.89.0 | 2026-12-30 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 443 | 7.0 | 3763853 | 785.0 |
| 1.88.1 | 2026-12-30 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 443 | 6.9 | 3757444 | 780.7 |
| 1.88.0 | 2026-12-30 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 443 | 7.0 | 3761698 | 781.4 |

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Wasm total render wall time (ms)"
    x-axis [1.59.1, 1.60.0, 1.60.1, 1.60.2, 1.61.0, 1.61.1, 1.61.2, 1.62.0, 1.62.1, 1.70.2, 1.70.3, 1.72.2, 1.73.0, 1.74.0, 1.75.0, 1.76.1, 1.77.0, 1.77.1, 1.78.0, 1.78.1, 1.79.0, 1.79.1, 1.80.0, 1.80.1, 1.82.1, 1.83.0, 1.83.1, 1.84.0, 1.84.1, 1.85.0, 1.85.1, 1.86.0, 1.87.0, 1.87.1, 1.88.0, 1.88.1, 1.89.0, 1.89.1, 1.90.0, 1.90.1, 1.91.0, 1.91.1, 1.92.0, 1.92.1, 1.93.0, 1.93.1, 1.94.0, 1.94.1, 1.95.0, 1.95.1, 1.95.2, 1.95.3, 1.96.0, 1.96.1]
    y-axis "Render time (ms)" 0 --> 1000
    line [134.5, 99.8, 75.7, 70.5, 69.8, 66.8, 65.5, 72.6, 74.3, 50.8, 51.2, 48.5, 48.9, 50.2, 49.3, 50.2, 49.4, 49.9, 49.7, 50.7, 48.8, 50.7, 49.2, 51.7, 759.8, 788.4, 767.5, 761.3, 793.9, 795.5, 788.4, 793.9, 779.0, 791.8, 781.4, 780.7, 785.0, 778.4, 778.7, 776.6, 776.3, 785.9, 788.6, 796.0, 773.3, 795.3, 790.9, 768.6, 765.2, 786.4, 780.8, 784.2, 772.1, 783.6]
```

Full history: [`docs/wasm-render-time-history.json`](docs/wasm-render-time-history.json) · report: [`docs/wasm-render-time-report.md`](docs/wasm-render-time-report.md) · graph: [`docs/wasm-render-time.svg`](docs/wasm-render-time.svg)

<!-- wasm-render-history:end -->


































## Tests and proof

- `cargo test --workspace` runs unit, integration, CLI and doctests.
- `tests/fixtures/` holds small PDFs, each named after the structure it proves;
  they are generated deterministically by `tests/fixtures/make_fixtures.py` and
  `examples/make_encrypted_fixture.rs` (`cargo fixtures`).
- `tests/robustness.rs` opens every fixture from every truncation and sampled
  mutations and exercises the read API on anything that still opens.
- `crates/pdf2-render/tests/calibration.rs` proves renderer arithmetic against
  fixtures whose pixels follow from ISO 32000; golden images are a regression
  net, not the oracle.
- `crates/pdf2-bench` gates throughput and allocation against
  [`docs/performance-baseline.json`](docs/performance-baseline.json); method and
  budgets are in [`docs/PERFORMANCE.md`](docs/PERFORMANCE.md).

## Development

`AGENTS.md` is the repository rulebook (invariants, pipeline, release flow).
The local gate is the same sequence CI runs:

```sh
cargo gate        # fmt, clippy -D warnings, tests, all-features, rustdoc -D warnings
cargo gate --full # plus no_std, wasm smoke/size budgets, demo and benchmark budgets
```

`main` is protected: changes land through green pull requests. CI also tests
the MSRV (1.100), beta, `cargo package`, licences/advisories, semver and the
independent-engine oracle comparison. The demo is driven in headless Chrome
with `cargo run -q -p xtask -- demo`.

## Compatibility and links

- [`docs/FEATURES.md`](docs/FEATURES.md) — clause ledger: shipped, partial,
  scheduled, refused.
- [`docs/SPEC-MAP.md`](docs/SPEC-MAP.md) — ISO 32000-2 clauses mapped to code.
- [`docs/RENDERING.md`](docs/RENDERING.md) — renderer coverage and limits.
- [`docs/CORPUS.md`](docs/CORPUS.md) — real-file corpus results.
- [`docs/PERFORMANCE.md`](docs/PERFORMANCE.md) — benchmark method and budgets.
- [`docs/RELEASING.md`](docs/RELEASING.md) and [`CHANGELOG.md`](CHANGELOG.md) —
  release history and process.
- Public `pdf2` API and documented format behaviour are semver-covered: adding
  an API, filter, font case or document feature is a minor release; changing or
  removing one is a major release. Rendering fidelity beyond the documented
  scope, benchmark numbers and error-message wording are not covered.

## Legal

Dual-licensed under `MIT` or the [UNLICENSE](http://unlicense.org/).
