# PDF 2.0 Rust library

[![CI](https://github.com/pdf2-rs/pdf2/actions/workflows/ci.yml/badge.svg)](https://github.com/pdf2-rs/pdf2/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/pdf2.svg)](https://crates.io/crates/pdf2)
[![docs.rs](https://docs.rs/pdf2/badge.svg)](https://docs.rs/pdf2)

A reader and writer for PDF 1.x and PDF 2.0 (ISO 32000-2). No `unsafe`, no C
dependencies, and the format is implemented in this crate rather than wrapped: the four dependencies (`miniz_oxide`, `aes`, `cbc`, `sha2`) only
supply DEFLATE and AES/SHA primitives, and everything else is `core` + `alloc`,
so the library also builds without a standard library.

## Status

The gate is `cargo test --workspace`, `cargo fmt --all --check` and
`cargo clippy --workspace --all-targets -- -D warnings`; all three pass on every
commit.

Working today:

- Classic cross-reference tables, `/Prev` chains and incremental updates.
- Cross-reference streams (`/Type /XRef` with `/W` and `/Index`), object
  streams (`/ObjStm`) and hybrid files (`/XRefStm`).
- Filters: FlateDecode (with PNG 10–15 and TIFF 2 predictors), LZWDecode,
  ASCIIHexDecode, ASCII85Decode and RunLengthDecode, including `/Filter` and
  `/DecodeParms` arrays and indirect `/Length`. Every stream decodes under a
  **256 MiB budget** (`Document::set_decoded_limit` moves it), so a
  decompression bomb is refused instead of allocated, and an image is measured
  from its `/Width`, `/Height` and colour space before its stream is touched, so
  a lying `/Width` allocates nothing.
- Every base object type, parsed and re-serialized byte-for-byte.
- The document model: catalog, page tree with inherited `/MediaBox`,
  `/CropBox`, `/Rotate` and `/Resources`, page content streams, and XMP
  `/Metadata`.
- Content-stream interpretation and text extraction for simple fonts:
  `BT`/`ET`, `Tf`, `Td`, `TD`, `T*`, `TL`, `Tm`, `Tj`, `TJ`, `'`, `"`, with
  `StandardEncoding`, `WinAnsiEncoding` and `/Differences` arrays. Line breaks
  come from the positioning operators, spaces from the text itself or from wide
  `TJ` adjustments, and a simple font's `/ToUnicode` map replaces the encoding
  where present; inline images are skipped.
- Lazy object fetching with a cache, and every malformed input reported as an
  `Err` instead of a panic — `tests/robustness.rs` opens every fixture from
  every truncation and from sampled mutations and exercises the whole read API
  on whatever still opens.
- Writing PDF 2.0 files: `Document::new()` builds a document, `add_page` appends
  pages, `encrypt(user, owner, permissions)` selects `/V 5 /R 6` AES-256
  encryption, and `save()` emits a `%PDF-2.0` header, a Flate-compressed `/ObjStm`
  for non-stream objects, a compressed `/Type /XRef` cross-reference stream with
  recorded byte offsets, XMP `/Metadata` and no `trailer`/`Info` dictionaries.
  Files written by this crate are read back by it — the writer has no other
  proof, and `tests/writer.rs` compares the whole object graph.
- AES-256 encryption, read side: `/V 5 /R 6` with the standard security
  handler. User and owner passwords are both accepted; strings, streams, object
  streams and XMP metadata are decrypted, `/EncryptMetadata` is honoured, and
  the `/Perms` tamper check is verified. The legacy revisions are read too:
  `/V 1`, `/V 2` and `/V 4` (revisions 2–4, RC4 and AES-128-CBC), with the
  per-object keys, the owner-password path and the `/ID` they derive from.
  `/R 5` is refused: it is the deprecated draft of revision 6.

- PDF 1.x as well as 2.0: the header gate accepts both (`%PDF-1.4`–`%PDF-2.x`),
  and a committed corpus of 25 real files measures what that means:
  **25 parse and render, 24 are fully readable** (`cargo run -q -p xtask -- corpus`,
  [`docs/CORPUS.md`](docs/CORPUS.md)).

## Compared with

The honest version, including the column where we lose. Detail, sources and
check dates: [`docs/COMPETITORS.md`](docs/COMPETITORS.md); what each gap would
cost: [`docs/GAPS.md`](docs/GAPS.md); how claims are checked:
[`docs/PROOF.md`](docs/PROOF.md); what is shipped, scheduled, refused or
unplanned, feature by feature: [`docs/FEATURES.md`](docs/FEATURES.md); what comes
next and what each piece would cost: [`docs/OBJECTIVES.md`](docs/OBJECTIVES.md).

| | this crate | [hayro](https://github.com/LaurenzV/hayro) | [pdfium-render](https://github.com/ajrcarey/pdfium-render) | [lopdf](https://github.com/J-F-Liu/lopdf) |
| --- | --- | --- | --- | --- |
| Shape | one crate and one model: read, extract, render in the sibling crate, edit and write | read + render, plus page copies through `hayro-write` | C library wrapped in Rust: read, edit, render, extract | edit and rewrite; no rendering or extraction |
| PDF 1.x and 2.0 | 1.x and 2.x | 1.x–2.0 in practice | 1.x–2.0 | 1.x–2.0 |
| Text extraction | simple and `/ToUnicode` composite fonts, reading order | not offered | yes, through pdfium | not offered |
| Rendering | paths, curves, fills, strokes, clips, transforms, text, images, shadings, patterns, transparency, form XObjects, annotations; DCT and CCITT by default, JPEG 2000 and JBIG2 behind features | the strongest pure-Rust renderer: 1 600+ visual tests | the strongest overall, being Chromium's engine | none |
| Editing an opened file | yes: `MutableDocument` overlays a file and saves incrementally, encryption carried | page copies only | yes | yes |
| No C, no `unsafe`, `no_std`, wasm | yes, with size budgets in CI | no | no | no |
| Licence | Unlicense OR MIT | Apache-2.0 | MIT/Apache-2.0 | MIT |
| Adoption (2026-11-18) | 2 246 downloads | 5 628 585 | 4 079 913 | 31 170 028 |

If you need the best possible rendering today, use hayro or pdfium. If you need
to edit a document, use lopdf. If you need the same model to read a file, say
what it contains, draw it and write it again — in one dependency, without C, and
in places a C library cannot go — that is the gap this crate is trying to fill,
and [`docs/ROADMAP-NEXT.md`](docs/ROADMAP-NEXT.md) says how it closes.

## Limits

Deliberately out of scope for the `pdf2` library: rasterising (that is
`crates/pdf2-render`, which shares the same model), PDF/A validation, form
filling, JavaScript and XFA. Image codecs are the renderer's: DCT and CCITT are
on by default, JPEG 2000 and JBIG2 are cargo features off by default, and the
size decision is [ADR 0007](docs/adr/0007-decoder-features.md). What is still
missing is ranked in [`docs/OBJECTIVES.md`](docs/OBJECTIVES.md), and a file that
needs something unsupported is reported by name rather than silently misread —
[`docs/CORPUS.md`](docs/CORPUS.md) counts how often that happens on real files.

Known limits inside the supported surface:

- One stream may decode to at most 256 MiB by default. It is a budget, not a
  guess: a 1 MiB file can otherwise expand to a gigabyte, which in a browser tab
  is a denial of service. `Document::set_decoded_limit` raises or lowers it, and
  `Error::Limit` names the budget it refused.

- Text extraction: composite (Type0) fonts with a `/ToUnicode` map and an
  Identity encoding are read (codes split by the CMap's code space, CID widths
  from `/W` and `/DW`); two predefined CJK CMaps ship as data (Adobe-Japan1
  `90ms-RKSJ-H` and `UniJIS-UCS2-H`), so those pages extract their text, while
  any other CMap-encoded font is reported by the CMap name it needs — the data is
  generated (`cargo run -q -p xtask -- cmaps`) and its size is recorded against
  the wasm budget; `MacRomanEncoding` is complete, including the PDF-specific
  code points (0xCA space, 0xDB currency); single-character Adobe Glyph List
  names and the `ff`/`fi`/`fl`/`ffi`/`ffl`/`st`/`longs`/`longst` ligatures
  resolve through a generated table, while other glyph names are skipped
  rather than guessed. Text in Form XObjects is followed through `/Do` with
  the form's `/Matrix` and `/Resources`. Spaces are recognised from the text
  itself, from wide `TJ` adjustments, and from a gap between positioned runs when
  a simple font states `/Widths` or `/MissingWidth` (composite fonts do the same
  from `/W`/`/DW`); a line box's width comes from the stated widths, with
  `0.5 em` as the documented fallback.
- Encryption is read for revisions 2–6 (RC4, AES-128 and AES-256, with
  `/V 1/2/4/5`); an incremental save re-encrypts every appended object with the
  base's handler, and a new document is encrypted with `/V 5 /R 6` AES-256 when
  built with `DocumentBuilder::encrypt(user_password, owner_password,
  permissions)`. The library has no random source (`no_std`, no new
  dependencies), so a new encrypted document derives its salts, file key and
  per-payload IVs deterministically — the same document, passwords and permissions
  save byte-identically, and each password check still costs one Algorithm 2.B.
  `/ID`'s first string is frozen and the second is derived from what the save
  appended ([ADR 0006](docs/adr/0006-editing-mutation-model.md) §5).
- `/Count` in a page tree is treated as a hint and never trusted; pages are
  counted by walking.
- The environment this was built in has no `qpdf` or `verapdf`; the `oracle` CI
  job installs poppler, mupdf and Ghostscript and gates every push against their
  spread, so a rendering claim is checked by two independent engines rather than
  by this machine. Proof rests on committed fixtures, byte-exact
  round-trips and cross-checks against independent implementations (NIST
  SP 800-38A for AES-256-CBC, `base64.a85encode` for ASCII85, a separate
  encoder for LZW, Python for the PNG predictors).

## Features

| Feature | What it enables |
| --- | --- |
| `std` (default) | everything: the file-system helpers `Document::open_path`, `open_path_with_password` and `save_to_path`, and the `std::io::Error` conversion |
| `alloc` | the `no_std` build: `core` + `alloc`, no file system, no standard library |

```sh
cargo build                                  # std, the normal build
cargo build --no-default-features --features alloc
cargo build --no-default-features --features alloc --target thumbv7em-none-eabihf
```

Without `std`, `Document::open(&[u8])` and the in-memory writer are the entry
points; everything the parser, filters, document model, text extraction and
AES-256 decryption need lives in `core` and `alloc`. CI builds both targets for
`x86_64-unknown-linux-gnu` and `thumbv7em-none-eabihf`.

WebAssembly is tested the same way: `crates/pdf2-wasm-smoke` builds a browser
module (`wasm32-unknown-unknown`) driven from Node through a small C ABI, and a
WASI binary (`wasm32-wasip1`) that reads a fixture through `std::fs`; CI runs
both and fails if their gzip size passes the budget in
[docs/PERFORMANCE.md](docs/PERFORMANCE.md). The browser package is on npm as
`pdf2-wasm` (`npm install pdf2-wasm`, SLSA provenance), and the
[demo](https://pdf2-rs.github.io/pdf2/) runs it against a real file.

## Rendering

`crates/pdf2-render` rasterises a page into RGBA8 with the library's own
tokenizer: paths and curves, fills (non-zero and even-odd), strokes with the
three cap styles, miter/round/bevel joins and the miter limit, dashes and dash
phases, clipping through `q`/`Q`, the `cm` transform, `/MediaBox` origins and
`/Rotate` quarter turns, text through simple-font encodings   (embedded TrueType
  via `ttf-parser`, bundled Pdf2Sans/Pdf2Serif/Pdf2Mono outlines for the
  standard-14 Helvetica/Times/Courier families, bitmap fallback otherwise), and
  `/Image` XObjects
(DeviceGray/RGB/CMYK, `/Indexed`, `/ICCBased`, `/Decode`, nearest or bilinear
sampling).

Correctness is proven against arithmetic, not against the last render:
`tests/fixtures/calibration.pdf` holds six pages whose right pixels follow from
ISO 32000 — colour conversion, cap and join geometry, dash phases, the two fill
rules, a Bézier circle of known area, exact image block edges, `/Decode`
inversion, a rotated image, a shifted media box, a `/Rotate` page and text
scaling/spacing — and `crates/pdf2-render/tests/calibration.rs` asserts them.
[docs/RENDERING.md](docs/RENDERING.md) maps each page to its clause and lists
what is still unimplemented. `tests/fixtures/book.pdf` is the human check: a page
of book prose in an embedded Crimson Text subset, with the font's own metrics. Golden images pin the output as a regression net:

```sh
cargo run -p pdf2-render --bin pdf2-render-golden              # verify
cargo run -p pdf2-render --bin pdf2-render-golden -- --bless   # regenerate
```

## Working on this repository

`AGENTS.md` is the rulebook: invariants, the pipeline, and the dual publish
model (crates.io and npm, with separate tag namespaces). The gate is one
command, and it is the same sequence the CI Gate job runs:

```sh
cargo gate        # fmt --check, clippy -D warnings, tests, features, docs
cargo gate --full # plus no_std, the wasm modules and the benchmark budget
```

Lint levels live in `[workspace.lints]`, so clippy failures show up in a plain
`cargo build` too; `scripts/install-hooks.sh` adds a pre-commit format check and
a pre-push gate. `main` is protected: changes land as pull requests whose eleven
CI checks must be green; releases are tags pushed at a merged commit.

## Layout

The repository is a Cargo workspace: `pdf2` is the root package (the library in
`src/`, its tests and fixtures in `tests/`), and the tools live under `crates/`.
`crates/pdf2-cli` is the first member; it installs a `pdf2` binary.

| Module | Responsibility |
| --- | --- |
| `src/error.rs` | one `Error` enum, no panics in the read paths |
| `src/lexer.rs` | tokens: whitespace, comments, numbers, names, strings |
| `src/object.rs` | the object model and its serialization |
| `src/parser.rs` | objects and indirect objects, streams by `/Length` |
| `src/filter.rs` | stream filters and predictors |
| `src/document.rs` | cross-reference tables and streams, object fetching |
| `src/page.rs` | page tree, boxes, XMP metadata |
| `src/content.rs` | content streams and text extraction |
| `src/crypto.rs` | AES-256 revision 6 security handler |
| `src/writer.rs` | `Document::new()` … `save()`, optional encryption via `DocumentBuilder::encrypt` (`src/write_encryption.rs`, `src/write_encryption_save.rs`) |
| `crates/pdf2-cli/src/main.rs` | the `pdf2` command: `info`, argument parsing, exit codes |
| `crates/pdf2-render/src/` | the rasteriser: canvas, geometry, paths, scanline fill, content walker, PNG |
| `crates/pdf2-bench/src/` | the benchmark binary and baseline comparison |

## Command line

The workspace also ships a CLI, installed from
[`pdf2-cli`](crates/pdf2-cli/README.md):

```sh
cargo install pdf2-cli
pdf2 info file.pdf          # version, pages, encryption, metadata
pdf2 pages file.pdf         # object id, boxes, rotation, content ids per page
pdf2 images file.pdf --page 1 # image XObjects and inline images on a page
pdf2 fonts file.pdf --all   # font resources: subtype, encoding, embedding, widths
pdf2 text file.pdf --all    # extracted text
pdf2 check file.pdf         # decode and extract every page, report failures

pdf2 fill form.pdf First "Ada" --out filled.pdf     # set a form field
pdf2 set-choice form.pdf Choice alpha --out filled.pdf # select a choice option
pdf2 regenerate-form-appearances form.pdf --out filled.pdf # rebuild appearances
pdf2 attach file.pdf note.bin note.txt --out out.pdf # embed a file
pdf2 set-outlines file.pdf --outlines bookmarks.json --out edited.pdf
pdf2 set-named-destinations file.pdf --destinations destinations.json --out edited.pdf
pdf2 clear-named-destinations file.pdf --out edited.pdf
pdf2 add-link file.pdf --page 1 --rect 10 10 100 30 --named-dest chapter --out edited.pdf
pdf2 set-open-action file.pdf --dest chapter --out edited.pdf
pdf2 set-measurement file.pdf --page 1 --measure measure.json --out out.pdf
pdf2 set-requirements file.pdf --requirements requirements.json --out out.pdf
pdf2 set-box file.pdf --page 1 --box crop --rect 0 0 200 300 --out out.pdf
pdf2 rotate file.pdf --page 1 --degrees 90 --out out.pdf
```

Every command takes `--password <pw>` for encrypted files, and reading commands
take `--json` for machine-readable output; exit codes are 0 (ok), 1 (bad
command line) and 2 (unreadable file or malformed input). Editing commands
write an incremental copy to `--out`; see
[`crates/pdf2-cli/README.md`](crates/pdf2-cli/README.md#editing-commands) for
all of them and the `set-outlines` JSON schema.

## Usage

```rust,no_run
use pdf2::{Document, ObjectId};

fn main() -> Result<(), pdf2::Error> {
    let document = Document::open(std::fs::read("file.pdf")?)?;
    println!("PDF {}", document.version());

    for page in document.pages()? {
        println!("media box: {:?}, rotate: {}", page.media_box, page.rotate);
        let content = document.page_content(&page)?;
        println!("{} content bytes", content.len());
    }

    if let Some(stream) = document.get_object(ObjectId::new(4, 0))?.as_stream() {
        let decoded = document.decode_stream(stream)?;
        println!("{} decoded bytes", decoded.len());
    }

    if let Some(xmp) = document.metadata()? {
        println!("{} bytes of XMP", xmp.len());
    }

    Ok(())
}
```

An encrypted file takes its password:

```rust,no_run
use pdf2::Document;

fn main() -> Result<(), pdf2::Error> {
    let bytes = std::fs::read("secret.pdf")?;
    let document = Document::open_with_password(bytes, b"user")?;
    println!("{} page(s)", document.page_count()?);
    Ok(())
}
```

Writing looks like this (also available as `cargo run --example write`):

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

## Performance

Corpus render wall time is measured with `cargo run --release -p pdf2-bench -- --render-report docs --render-readme README.md`
on the release host and recorded by `scripts/release.sh` for every release. Rows with different hosts
are not directly comparable; the chart follows the latest host. The scheduled
render-time report also runs in CI against the `render-time-report` branch.

Wasm render wall time is measured with `node --no-warnings crates/pdf2-wasm/bench.mjs --report docs --readme README.md`
against the packaged web build (wasm-opt output; committed fixtures and Tier A corpus, 7 runs) and
recorded by `scripts/release.sh` beside the corpus history. The `wasm package` CI job publishes the report
artifact; rows from different hosts are not directly comparable.

<!-- render-history:start -->

**Latest corpus render wall time: 44.7 ms** across 1650 pages (1.80.1 · 2026-12-24 · macos-aarch64).

_Measured on: localhost Darwin/arm64 Apple M3._

| Release / commit | Date | Platform | Host | Pages | Render time (ms) |
| --- | --- | --- | --- | ---: | ---: |
| 1.80.1 | 2026-12-24 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1650 | 44.7 |
| 1.80.0 | 2026-12-24 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1650 | 44.5 |
| 1.79.1 | 2026-12-24 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1639 | 44.5 |
| 1.79.0 | 2026-12-24 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1639 | 49.4 |
| 1.78.1 | 2026-12-24 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1629 | 45.9 |
| 1.78.0 | 2026-12-24 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1629 | 45.2 |
| 1.77.1 | 2026-12-24 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1619 | 45.8 |
| 1.77.0 | 2026-12-24 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1619 | 45.6 |
| 1.76.1 | 2026-12-24 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1609 | 45.4 |
| 1.76.0 | 2026-12-24 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1609 | 46.6 |
| 1.75.1 | 2026-12-24 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1599 | 46.1 |
| 1.75.0 | 2026-12-24 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1599 | 45.4 |
| 1.74.1 | 2026-12-24 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1591 | 46.0 |
| 1.74.0 | 2026-12-23 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1591 | 45.9 |
| 1.73.0 | 2026-12-23 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1577 | 45.1 |
| 1.72.2 | 2026-12-23 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1564 | 45.5 |
| 1.72.1 | 2026-12-23 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1564 | 45.3 |
| 1.72.0 | 2026-12-23 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1564 | 46.2 |
| 1.71.2 | 2026-12-23 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1550 | 46.6 |
| 1.71.1 | 2026-12-23 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 1550 | 47.0 |

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Corpus total render wall time (ms)"
    x-axis [1.48.0, 1.48.1, 1.49.0, 1.49.1, 1.50.0, 1.50.1, 1.51.0, 1.51.1, 1.52.0, 1.52.1, 1.53.0, 1.53.1, 1.54.0, 1.54.1, 1.55.0, 1.55.1, 1.55.2, 1.56.0, 1.56.1, 1.56.2, 1.57.0, 1.57.1, 1.57.2, 1.58.0, 1.59.0, 1.59.1, 1.60.0, 1.60.1, 1.60.2, 1.61.0, 1.61.1, 1.61.2, 1.62.0, 1.62.1, 1.62.2, 1.63.0, 1.63.1, 1.63.2, 1.64.0, 1.64.1, 1.64.2, 1.64.3, 1.64.4, 1.64.5, 1.65.0, 1.65.1, 1.65.2, 1.66.0, 1.66.1, 1.66.2, 1.67.0, 1.67.1, 1.67.2, 1.68.0, 1.68.1, 1.68.2, 1.69.0, 1.69.1, 1.69.2, 1.70.0, 1.70.1, 1.70.2, 1.70.3, 1.71.0, 1.71.1, 1.71.2, 1.72.0, 1.72.1, 1.72.2, 1.73.0, 1.74.0, 1.74.1, 1.75.0, 1.75.1, 1.76.0, 1.76.1, 1.77.0, 1.77.1, 1.78.0, 1.78.1, 1.79.0, 1.79.1, 1.80.0, 1.80.1]
    y-axis "Render time (ms)" 0 --> 5000
    line [3366.1, 3444.9, 969.1, 966.8, 668.2, 638.1, 641.7, 642.1, 644.9, 639.2, 654.5, 649.5, 640.6, 403.1, 395.8, 319.0, 275.1, 234.5, 201.2, 169.8, 112.1, 97.7, 93.1, 91.9, 90.9, 88.3, 89.9, 80.1, 77.5, 78.0, 74.4, 73.9, 67.5, 61.8, 60.2, 61.8, 58.2, 53.8, 55.2, 54.8, 54.6, 52.7, 52.4, 53.3, 53.9, 118.6, 51.0, 52.3, 51.7, 52.6, 52.4, 52.3, 49.7, 49.9, 49.5, 48.7, 48.6, 48.5, 47.9, 47.4, 47.1, 47.9, 47.5, 48.3, 47.0, 46.6, 46.2, 45.3, 45.5, 45.1, 45.9, 46.0, 45.4, 46.1, 46.6, 45.4, 45.6, 45.8, 45.2, 45.9, 49.4, 44.5, 44.5, 44.7]
```

Full counter-aware history: [`docs/render-time-history.json`](docs/render-time-history.json) · report: [`docs/render-time-report.md`](docs/render-time-report.md) · graph: [`docs/render-time.svg`](docs/render-time.svg)

<!-- render-history:end -->

<!-- wasm-render-history:start -->

**Latest wasm render wall time: 51.7 ms** across 348 pages (1.80.1 · 2026-12-24 · macos-aarch64; Node v26.15.1; wasm 3927.7 KiB raw / 1421.0 KiB gzip; load 4.45 ms).

_Measured on: localhost Darwin/arm64 Apple M3._

| Release / commit | Date | Platform | Host | Pages | Load (ms) | Wasm gzip (B) | Render time (ms) |
| --- | --- | --- | --- | ---: | ---: | ---: | ---: |
| 1.80.1 | 2026-12-24 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 348 | 4.5 | 1455134 | 51.7 |
| 1.80.0 | 2026-12-24 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 348 | 3.7 | 1448612 | 49.2 |
| 1.79.1 | 2026-12-24 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 337 | 4.1 | 1441288 | 50.7 |
| 1.79.0 | 2026-12-24 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 337 | 3.6 | 1436946 | 48.8 |
| 1.78.1 | 2026-12-24 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 327 | 4.2 | 1416892 | 50.7 |
| 1.78.0 | 2026-12-24 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 327 | 3.6 | 1414182 | 49.7 |
| 1.77.1 | 2026-12-24 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 317 | 3.9 | 1399681 | 49.9 |
| 1.77.0 | 2026-12-24 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 317 | 3.9 | 1396582 | 49.4 |
| 1.76.1 | 2026-12-24 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 307 | 3.8 | 1379469 | 50.2 |
| 1.75.0 | 2026-12-24 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 297 | 3.5 | 1356105 | 49.3 |
| 1.74.0 | 2026-12-23 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 289 | 3.8 | 1337203 | 50.2 |
| 1.73.0 | 2026-12-23 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 275 | 4.0 | 1314768 | 48.9 |
| 1.72.2 | 2026-12-23 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 262 | 3.9 | 1276339 | 48.5 |
| 1.72.1 | 2026-12-23 | macos-aarch64 | MacBook-Air.local Darwin/arm64 Apple M3 | 262 | 4.6 | 1270336 | 51.1 |
| 1.72.0 | 2026-12-23 | macos-aarch64 | MacBook-Air.local Darwin/arm64 Apple M3 | 262 | 3.9 | 1267146 | 50.4 |
| 1.71.2 | 2026-12-23 | macos-aarch64 | MacBook-Air.local Darwin/arm64 Apple M3 | 248 | 3.8 | 1252987 | 50.6 |
| 1.71.1 | 2026-12-23 | macos-aarch64 | MacBook-Air.local Darwin/arm64 Apple M3 | 248 | 4.2 | 1251507 | 50.8 |
| 1.71.0 | 2026-12-23 | macos-aarch64 | MacBook-Air.local Darwin/arm64 Apple M3 | 248 | 3.9 | 1249141 | 51.0 |
| 1.70.3 | 2026-12-23 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 230 | 3.7 | 1213707 | 51.2 |
| 1.70.2 | 2026-12-23 | macos-aarch64 | localhost Darwin/arm64 Apple M3 | 230 | 3.8 | 1212418 | 50.8 |

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Wasm total render wall time (ms)"
    x-axis [1.59.1, 1.60.0, 1.60.1, 1.60.2, 1.61.0, 1.61.1, 1.61.2, 1.62.0, 1.62.1, 1.70.2, 1.70.3, 1.72.2, 1.73.0, 1.74.0, 1.75.0, 1.76.1, 1.77.0, 1.77.1, 1.78.0, 1.78.1, 1.79.0, 1.79.1, 1.80.0, 1.80.1]
    y-axis "Render time (ms)" 0 --> 200
    line [134.5, 99.8, 75.7, 70.5, 69.8, 66.8, 65.5, 72.6, 74.3, 50.8, 51.2, 48.5, 48.9, 50.2, 49.3, 50.2, 49.4, 49.9, 49.7, 50.7, 48.8, 50.7, 49.2, 51.7]
```

Full history: [`docs/wasm-render-time-history.json`](docs/wasm-render-time-history.json) · report: [`docs/wasm-render-time-report.md`](docs/wasm-render-time-report.md) · graph: [`docs/wasm-render-time.svg`](docs/wasm-render-time.svg)

<!-- wasm-render-history:end -->


























































## Tests and fixtures

`cargo test --workspace` runs unit tests next to each module, integration tests
in `tests/*.rs`, doc-tests that compile the examples above, and the `pdf2-cli`
binary tests, which execute the built binary against the committed fixtures.

The fixtures in `tests/fixtures/` are small, committed PDFs, each named after
the structure it proves — see `tests/fixtures/README.md`. Six are generated by
`tests/fixtures/make_fixtures.py` (offsets and zlib streams computed there), and
the encryption pair by `cargo run --example make_encrypted_fixture`, because no
external PDF tool is available to produce them. Both generators are deterministic:
re-running them reproduces every byte.

Benchmarks and the memory numbers live in `crates/pdf2-bench`, gated in CI
against [`docs/performance-baseline.json`](docs/performance-baseline.json) —
method, reference numbers and budgets are in
[docs/PERFORMANCE.md](docs/PERFORMANCE.md).

`tests/robustness.rs` is the single corpus that opens every fixture from every
truncation, from sampled byte mutations and from single-byte deletions, and then
exercises pages, metadata, content decoding and text extraction on anything that
still opens.

## CI and releases

Changes are listed in [CHANGELOG.md](CHANGELOG.md).

`.github/workflows/ci.yml` runs the gate in this README's *Status* section on
stable, on beta and on the declared MSRV (1.100), builds the docs with warnings
denied, and packages the crate.

`rust-toolchain.toml` pins stable (with `rustfmt` and `clippy`) for local work.
The MSRV stays checkable with `cargo +1.100 test`, because an explicit
`+toolchain` argument outranks that file — which is also how CI names every
toolchain it uses. It is the current stable, so the MSRV job is also what stops an
API that only exists in 1.101 from slipping in; [docs/MSRV.md](docs/MSRV.md) says
what each release from 1.88 to 1.100 brought and whether this crate used it.

Releases are published from `.github/workflows/publish.yml` on a `v*` tag using
[crates.io trusted publishing](https://crates.io/docs/trusted-publishing/) —
OIDC, short-lived tokens, no secrets. See [docs/RELEASING.md](docs/RELEASING.md)
for the one-time crates.io configuration and the tag-and-push flow.

The way from here to 1.0 — proof-of-use tools, `no_std` and wasm targets, a
rendering crate and a wasm package, with the gates between alpha, beta, rc and
1.0 — is planned in [docs/ROADMAP.md](docs/ROADMAP.md). Upgrading from
`0.2.0-alpha.1` needs nothing beyond the version bump, but the feature flags are
worth knowing: see [docs/MIGRATING.md](docs/MIGRATING.md).

## Compatibility policy

From `0.7.0-rc.1` the public API is frozen; `1.0.0` changes no signatures.

- **Covered by semver**: every public item of `pdf2` (types, functions, trait
  implementations) and the file-format behaviour documented in
  `docs/SPEC-MAP.md` — the features listed under *Status* keep working for the
  documents they claim to support.
- **Not covered**: rendering fidelity beyond the documented scope, benchmark
  numbers, the content of error messages, and anything listed under *Limits* or
  out of scope. Adding a new API item, a new filter, a new font case or a new
  document feature is a minor release; changing or removing one is a major
  release.
- The tools (`pdf2-cli`, `pdf2-render`, `pdf2-wasm`) follow their own semver
  lines, starting at 1.0 alongside the library.

## Legal

Dual-licensed under `MIT` or the [UNLICENSE](http://unlicense.org/).
