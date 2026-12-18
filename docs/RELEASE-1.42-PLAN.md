# Shift plan — 2026-12-18 17:08–20:00 CET

Window: **2h52m**, stopping on the local clock at 20:00 CET. Last cut:
`1.41.0` (features, 2026-12-18 16:18 CET). The next window is **Performance**,
and this shift is reserved for **one performance-only release**, `1.41.1`
(patch, no new public API). There is **no fixed release-count cap** per shift:
the cap is what fits under crates.io's 20-versions-per-crate/24-hour limit and
what the clock allows. Here the deep performance dive is the work, so the plan
is one release rather than a train.

| # | Release | Theme | Bundle | Cut target |
|---|---|---|---|---|
| 1 | `1.41.1` | Performance | 4–8 independent, measured optimizations | 19:00 CET |

A feature, correctness or security change is not folded into `1.41.1`; any
found along the way stays on a branch for its own window. If the performance
bundle has fewer than four green, measured PRs, do not cut: carry it to the
next performance window. A second release is not planned; it may be cut only
if a full compliant bundle is already green, crates.io quota allows it and it
can finish before 20:00.

Rules carried over:

- Every optimization is its own PR, keeps observable output/pixels/text
  identical, and reports measured before/after numbers in the commit message,
  PR body and `CHANGELOG.md`: workload, command, machine, repetitions and the
  median (allocations or peak RSS where memory is the target). No numbers, no
  merge.
- Each accepted PR must move its named target metric by at least **10%**
  (median of at least 5 runs, same machine, no concurrent load); every
  `pdf2-bench --check` metric stays within the 10% tolerance and the corpus
  aggregate must not regress.
- crates.io quota preflight before the cut: fewer than 20 versions per crate
  in the trailing 24 hours, with headroom for the four crates and the npm
  package. This shift's one cut consumes one version of each crate.
- `scripts/release.sh 1.41.1 --theme performance` runs `cargo gate --full`,
  merges the release PR, waits for `main` CI and Pages, pushes the five tags
  one per push and verifies crates.io, npm, GitHub releases, docs.rs and the
  deployed demo.
- The file-length gate is part of `cargo gate`; wasm-touching PRs re-measure
  npm and demo bundles against the `docs/PERFORMANCE.md` budgets.
- Stop on the local clock at 20:00 CET regardless of branch state.

## Phase 0 — baseline and corpus (17:08–17:35 CET)

The committed benchmark (`cargo run --release -p pdf2-bench -- --runs 5
--json`) covers generated stress files and `tests/fixtures`; the real-world
suite is the local corpus under `/tmp/pdf2-corpus/files`: 150 PDFs and **813
page render cases**. The existing `scan_v5.jsonl` gives a starting point:
total page time **333.6 s**, worst page **5.05 s**, with the slowest files
dominated by dense vector/annotation pages. Re-measure it fresh before any
optimization; do not treat that historical total as the baseline.

1. **Extend the corpus locally.** Add PDFs already on the drive:
   the 26 files in `corpus/`, the private PDFs already on this drive,
   and the PDFs outside this repository under `/Volumes/main/projects`
   (found **130** outside the repo and **108** inside it, including fixtures
   and generated test outputs). Deduplicate by SHA-256; skip encrypted files
   that need an unknown password and files over a sane size ceiling; target
   **1,000+ unique page cases**. Keep an opaque-ID manifest and all private
   paths/filenames out of the repository; never commit the private PDFs. A
   pattern that needs a permanent regression test becomes a generated
   synthetic fixture in `tests/fixtures/`.
2. **Record the baseline.** For every page: wall time, peak RSS and
   allocations where the harness supports them; report total, median, p95 and
   the top 20 slow pages with opaque IDs. Also record `pdf2-bench --runs 5`
   for the committed groups and a headless-Chrome demo render at 1× and 2× on
   the five slowest corpus PDFs.
3. **Profile before editing.** Profile the top renderer pages (and text
   extraction / document-open paths where the benchmark says they matter), in
   release builds, and only then choose the 4–8 changes below. Record each
   chosen hotspot and the baseline number in the PR that fixes it.

## Release bundle — `1.41.1` (Performance only)

Pick 4–8 from the measured hotspots; each is a separate PR with a pre-merge
before/after report. Candidate buckets, in expected order of corpus payoff:

1. **Rasterizer scan conversion and span fill** (`crates/pdf2-render/src/raster.rs`):
   reuse span/crossing scratch buffers across scanlines, avoid per-span
   allocations, and tighten clipping/sorting on dense vector pages. Target:
   ≥20% on the top-20 slow pages and ≥10% on the extended corpus total;
   golden/corpus pixels byte-identical.
2. **Renderer graphics-state and glyph path work** (`crates/pdf2-render/src/walk.rs`,
   `font.rs`): avoid cloning unchanged state or glyph data on repeated text
   runs; reuse per-page scratch buffers. Target: ≥10% on the top-20
   text-heavy pages and no regression in `pages-*` benchmark groups; pixels
   identical.
3. **Annotation appearance and image hot paths** (`walk.rs`, `image.rs`):
   measure the slow annotation-heavy corpus pages, eliminate repeated
   resolution/decoding or scratch allocation, and keep the existing image
   cache and sampling contract. Target: ≥20% on the identified slow annotation
   page bundle; pixels byte-identical.
4. **Text extraction / content interpreter** (`src/content.rs`): reduce
   per-operator and per-glyph allocations and reuse interpreter buffers.
   Target: ≥10% on text-extraction benchmark/corpus cases; extracted text
   identical.
5. **Document open / cross-reference access** (`src/document.rs`): cheapen
   repeated object/xref lookups on large documents without weakening strict
   validation. Target: ≥15% on open+first-page median for the largest corpus
   documents; behaviour and errors unchanged.
6. **Wasm/browser render transfer** (`crates/pdf2-wasm`): remove avoidable
   copies/allocations in render output and measure the demo page accurately
   in headless Chrome. Target: ≥15% median demo render time on the five
   slowest corpus PDFs; npm/demo bundles stay within `docs/PERFORMANCE.md`
   budgets.

If profiling puts a different hotspot above these, it replaces the lowest
payoff candidate, with its own measured baseline. A PR that fails to show
≥10% on its target metric is dropped rather than merged.

## Cut and close (19:00–20:00 CET)

1. Freeze the bundle at 19:00; run the final baseline/corpus comparison on
   `main` and collect every PR's before/after numbers into the `Performance`
   section of `CHANGELOG.md`.
2. Run the crates.io quota preflight, then
   `scripts/release.sh 1.41.1 --theme performance --notes <file>`.
3. Verify all five tags, crates.io (`pdf2`, `pdf2-render`, `pdf2-cli`,
   `pdf2-wasm`) and npm at 1.41.1, five GitHub releases, docs.rs and Pages
   `build.json` showing version `1.41.1` and the release revision.
4. Confirm clean `main` and green CI; stop on the clock at 20:00 CET.
