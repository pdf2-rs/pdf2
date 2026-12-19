# Shift plan — 2026-12-19 06:53–11:00 CET

Window: **4h07m**, stopping on the local clock at **11:00 CET**. The last cut
was `1.42.1` (maintenance, 2026-12-18 22:02 CET), so the next window opens on
**Features**, cut as `1.43.0`; the matched maintenance release is `1.43.1`, and
a third feature cut (`1.44.0`) is conditional. There is **no fixed release-count
cap** per shift: the cap is what fits under crates.io's 20-versions-per-crate /
24-hour limit and what the clock allows.

| # | Release | Theme | Bundle | Cut target |
|---|---|---|---|---|
| 1 | `1.43.0` | Features | 10–15 features, one PR each | 08:45 CET |
| 2 | `1.43.1` | Maintenance | 3–6 correctness + 3–6 performance + 3–6 security fixes, one PR each | 09:55 CET |
| 3 | `1.44.0` | Features (conditional) | 10–15 fresh features, one PR each; only if a complete green bundle is ready by 10:15, `1.43.1` has finished publishing, and the cut can finish by 10:50 | 10:30 CET |

Rules carried over:

- Releases are themed and serialized. A feature release carries only features
  (10–15, one PR each); a maintenance release carries 3–6 correctness, 3–6
  performance and 3–6 security fixes (one PR each), with no `Added` entries.
  A slot missing its minimum bundle is skipped and carried to the next window;
  there are no thin or mixed releases.
- Every performance change reports measured before/after numbers in the commit
  message, PR body and `CHANGELOG.md`: workload, command, machine, repetitions
  (median), allocations/peak RSS where memory is the target. A change without
  numbers, or one that misses its ≥10% target metric, does not merge. Output
  (pixels/text/bytes) must stay identical, `pdf2-bench --check` stays within
  the 10% tolerance and the corpus aggregate must not regress.
- crates.io quota preflight before every cut: fewer than 20 versions per crate
  in the trailing 24 hours with headroom for all four crates and npm. At
  06:53 CET the trailing window holds **11** versions (`1.38.1`–`1.42.1`);
  `1.38.1` rolls off at **09:43 CET** and `1.39.0` at **10:44 CET**. The three
  planned cuts reach at most 13 trailing versions, leaving at least seven
  versions of headroom; re-check the preflight immediately before each cut.
- `scripts/release.sh <version> --theme <theme> --notes <file>` performs the
  mechanical release: version bump, `cargo gate --full`, release PR, main CI
  and Pages wait, five tags one per push, and verification from crates.io,
  npm, GitHub releases, docs.rs and the deployed Pages `build.json`.
- The file-length gate is part of `cargo gate`: new hand-written files stay at
  500 lines or fewer, legacy files never grow past their
  `docs/file-lengths.tsv` allowance. Wasm-touching PRs re-measure npm and demo
  bundles against the budgets in `docs/PERFORMANCE.md` and record the figures.
- Never commit private PDFs or filenames; use generated fixtures under
  `tests/fixtures/` and opaque IDs for local corpus measurements.
- Stop on the local clock at **11:00 CET** regardless of branch state.

## Phase 0 — baseline and preflight (06:53–07:05 CET)

1. Confirm `main` is clean at the `1.42.1` release commit, `cargo run -q -p
   xtask -- versions` agrees, and the latest `main` CI run is green.
2. Re-check the crates.io trailing window for `pdf2`, `pdf2-render`,
   `pdf2-cli` and `pdf2-wasm`; record the count in the shift log.
3. Record the baseline before performance edits: `cargo run --release -p
   pdf2-bench -- --runs 5` summary and the local opaque-ID corpus page times
   for the workloads named in Bundle B. Keep corpus paths and filenames out
   of the repository.
4. Verify candidate surfaces are not already exposed on `main` before opening
   a feature PR; replace a duplicate with the next candidate in the queue.

## Bundle A — `1.43.0` (Features)

Each item is one PR, with a round-trip test and, where wasm-visible,
`check-editing.mjs` coverage and regenerated TypeScript declarations. Verify
the surface is absent first. The bundle needs **10–15 green feature PRs** by
08:30 CET; skip any item that is not green by the cut target.

**Named destinations and catalog readers**

1. `addNamedDestination(name, page)` — add an explicit destination to the
   catalog `/Names /Dests` tree and return the saved bytes; reject duplicate
   names and out-of-range pages; wasm binding and round-trip test.
2. `removeNamedDestination(name)` — remove one named destination from the
   name tree without disturbing its siblings; wasm binding and sibling test.
3. `namedDestination(name)` — direct library and wasm reader for one named
   destination using the bounded name-tree lookup; return the same shape as
   one `namedDestinations()` entry; pin direct and indirect trees.
4. `documentPageMode()` — read the catalog `/PageMode` name or `null`; round
   trip with `setDocumentPageMode`.
5. `documentPageLayout()` — read the catalog `/PageLayout` name or `null`;
   round trip with `setDocumentPageLayout`.
6. `documentLanguage()` — read the catalog `/Lang` string or `null`; round
   trip with `setDocumentLanguage`.

**Form editing parity**

7. `setFieldChoiceValues(field, values)` — write a multi-select choice `/V`
   array, clearing it for an empty selection and refusing unknown export
   values; wasm binding and `check-editing.mjs` coverage.
8. `removeField(field)` — remove one form field from the AcroForm `/Fields`
   tree and its page widget references without disturbing siblings; refuse
   malformed or ambiguous names; wasm binding and fixture.

**Page content editing**

9. `appendPageContent(index, content)` — append a new content stream after the
   page's existing `/Contents`, preserving resources and boxes; wasm binding.
10. `prependPageContent(index, content)` — insert a new content stream before
    existing `/Contents`, preserving resources and boxes; wasm binding.
11. `clearPageContent(index)` — remove a page's `/Contents` while preserving
    the page dictionary, boxes and resources; wasm binding.

**Page transition and navigation readers**

12. `pageTransition(index)` — read the page's effective `/Trans` dictionary
    (`S`, `D`, `Dm`, `M`, `Di`) or `null`; round trip with
    `setPageTransition`.
13. `pageDuration(index)` — read the page's `/Dur` value or `null`; round
    trip with `setPageDuration`.
14. `pageTabOrder(index)` — read the page's `/Tabs` name or `null`; round
    trip with `setPageTabOrder`.
15. `pageAnnotationCount(index)` — return the number of annotation entries on
    a page using the existing bounded annotation traversal; wasm binding and
    a page with indirect `/Annots`.

Backup candidates if a listed item is already exposed or not green in time:
`hasNamedDestination(name)`, `pageWidgets(index)` (widget annotations as the
existing field-widget shape), and `removePageAnnotation(index, annotationIndex)`
(preserve remaining `/Annots`).

## Bundle B — `1.43.1` (Maintenance)

Pick **3–6 green fixes per theme** from the queues below; each fix is its own
PR with a failing fixture or bounded-time test and lands alone on a branch
prepared in parallel with Bundle A. Performance entries must carry the
measured numbers above.

**Correctness**

1. **Type 1 `seac` accent composition** (verify it is still missing first):
   draw base and accent glyphs through StandardEncoding and add an accented
   glyph to the Type 1 fixture; keep unknown glyph names refused.
2. **Page-label `/P` and `/St` indirect entries**: resolve indirect prefix
   strings and start numbers in `/PageLabels` ranges; pin a generated label
   tree and compare `pageLabels`/`pageLabel` output.
3. **PDF date offset validation**: reject out-of-range timezone offsets
   (`OHH'mm'`, hour > 23 or minute > 59) while retaining valid offset,
   `Z`/`z` and local-date forms; table-driven tests in `src/date.rs`.
4. **Form field `/Opt` indirect arrays and inherited `/Q`**: resolve indirect
   choice-option arrays and inherited quadding on every widget, with a
   generated choice-form fixture.

**Performance** (must report before/after numbers; target ≥10% on its named
metric, no benchmark/corpus regression)

1. **Borrow outline dictionaries during traversal**: stop cloning each
   outline dictionary while walking `/First`/`/Next`; measure outline-time
   median on the largest outline document in the local corpus and the bench
   budget.
2. **Avoid repeated page dictionary fetches in `associated_files`**: read
   `/AF` from page dictionaries already fetched by the page walk; measure on
   the largest corpus document and `objects-*`/`pages-*` bench groups.
3. **Pre-size aggregate annotation and link result vectors**: reserve from the
   sum of page `/Annots` lengths instead of growing per entry; measure
   `Document::annotations`/`links` median on the annotation-heavy corpus set.
4. **Reuse text-extraction line/glyph buffers**: avoid per-line temporary
   `Vec` allocations in `src/content.rs` where a page has many lines; measure
   extraction median on the text-heavy corpus subset and `extract` benchmark.
5. **Avoid page fetch clones in page-box/rotation queries**: reuse resolved
   page dictionaries where the page tree already supplies them; measure box
   query median on large page trees and the bench budget.

**Security**

1. **Cap form write-path widget and `/Kids` traversal**: bound widget count and
   sibling traversal in `set_text`/`set_button`/flag setters with the read-side
   limits (64 depth, 4096 siblings, 65,536 fields); add a deep/wide field
   fixture with a bounded-time assertion.
2. **Cap inline-image dictionary and continuation operands**: bound `BI`
   dictionary entries and `ID` continuation tokens at 4096 in both the renderer
   and extractor if the shared operand cap does not already cover them; add an
   over-limit fixture.
3. **Cap structure-tree traversal**: bound structure-tree depth and element
   count (64/65,536) on read paths that walk `/StructTreeRoot`; add a cyclic
   and over-deep fixture with a bounded-time assertion.
4. **Bound PostScript calculator/stitching function recursion**: cap type 3
   stitching nesting and type 4 procedure recursion to the existing function
   depth budget and return `TooMany` instead of recursing; add a cyclic
   `/Function` fixture.
5. **Cap `/Annots` and `/AF` on annotation/form write paths**: refuse an
   `/AcroForm /Fields` or page `/Annots` traversal past 4096 entries before
   copying dictionaries; add a bounded-time fixture for each path.

## Slot 3 — `1.44.0` (Features, conditional)

Only if at least 10 fresh feature PRs are green by **10:15 CET**, `1.43.1`
has finished publishing, the quota preflight permits, and the release script
can finish by **10:50 CET**. Use the annotation/navigation queue below; skip
any duplicate surface and carry unfinished work to the next window.

1. `addLinkAnnotation(index, rect, destination)` — append a `/Link` annotation
   with a bounded rectangle and an internal or URI action.
2. `removePageAnnotation(index, annotationIndex)` — remove one `/Annots` entry
   and preserve the rest.
3. `pageWidgets(index)` — return widget annotations using the existing field
   widget shape.
4. `setAnnotationContents(index, annotationIndex, text)` — replace or clear an
   annotation `/Contents` string.
5. `setAnnotationRect(index, annotationIndex, rect)` — replace an annotation
   `/Rect` with a normalised rectangle.
6. `setAnnotationHidden(index, annotationIndex, hidden)` — set or clear the
   hidden `/F` bit through indirect flag resolution.
7. `hasNamedDestination(name)` — boolean wrapper over the bounded direct
   lookup.
8. `clearNamedDestinations()` — remove the catalog `/Names /Dests` tree while
   leaving unrelated name trees intact.
9. `renameNamedDestination(old, new)` — atomically replace one name-tree key
   and refuse collisions.
10. `pageLinkCount(index)` — count link annotations on a page using the
    existing bounded link traversal.

If Slot 3 misses its cut target, skip it and close on the clock at 11:00 CET.

## Cut and close

1. Freeze each bundle only when its minimum green PRs are merged; skip a slot
   rather than cutting a thin release.
2. Run the crates.io quota preflight, then
   `scripts/release.sh <version> --theme <theme> --notes <file>`.
3. Verify all five tags, crates.io (`pdf2`, `pdf2-render`, `pdf2-cli`,
   `pdf2-wasm`) and npm at the version, five GitHub releases, docs.rs and the
   Pages `build.json` version and revision.
4. Confirm clean `main` and green CI; stop on the clock at **11:00 CET**.
