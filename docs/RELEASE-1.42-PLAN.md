# Shift plan — 2026-12-18 19:36–24:00 CET

Window: **4h24m**, stopping on the local clock at **24:00 CET**. The last cut
was `1.41.2` (performance, 2026-12-18 18:38 CET), so the next window opens on
**Correctness**, cut as a maintenance-only release (`1.41.3`) carrying the
required 3–6 correctness, 3–6 performance and 3–6 security fixes under their
own headings. There is **no fixed release-count cap** per shift: the cap is
what fits under crates.io's 20-versions-per-crate/24-hour limit and what the
clock allows. The second slot is a feature release (`1.42.0`); a third
maintenance cut (`1.42.1`) is conditional.

| # | Release | Theme | Bundle | Cut target |
|---|---|---|---|---|
| 1 | `1.41.3` | Maintenance (correctness-first) | 3–6 correctness + 3–6 performance + 3–6 security fixes, one PR each | 21:15 CET |
| 2 | `1.42.0` | Features | 10–15 features, one PR each | 23:00 CET |
| 3 | `1.42.1` | Maintenance (conditional) | 3–6 per maintenance theme from the next queue; only if a complete bundle is green by 23:05 and the cut finishes by 23:45, with quota headroom | 23:45 CET |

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
  19:36 CET the trailing window holds **16** versions (`1.35.0`–`1.41.2`);
  `1.35.0`, `1.35.1`, `1.36.0`, `1.36.1` and `1.36.2` roll off at 19:34,
  20:17, 20:41, 21:04 and 23:46 CET respectively, which leaves room for the
  three planned cuts if the preflight stays true at each cut.
- `scripts/release.sh <version> --theme <theme> --notes <file>` performs the
  mechanical release: version bump, `cargo gate --full`, release PR, main CI
  and Pages wait, five tags one per push, and verification from crates.io,
  npm, GitHub releases, docs.rs and the deployed Pages `build.json`.
- The file-length gate is part of `cargo gate`: new hand-written files stay at
  500 lines or fewer, legacy files never grow past their
  `docs/file-lengths.tsv` allowance. Wasm-touching PRs re-measure npm and demo
  bundles against the budgets in `docs/PERFORMANCE.md` and record the figures.
- Stop on the local clock at **24:00 CET** regardless of branch state.

## Phase 0 — baseline and local corpus (19:36–19:50 CET)

Use the local opaque-ID corpus assembled for the performance shift: **198
PDFs / 2,708 page cases**, deduplicated by SHA-256, with opaque IDs and all
paths/filenames kept outside the repository. Add any further PDFs already on
this drive that are readable and not duplicates; never commit private PDFs or
filenames. Record a quick render baseline for the performance entries before
editing (`pdf2 render` page medians, `pdf2-bench --runs 5`) and profile only
the workloads named by the selected performance fixes. A recurring pattern
becomes a generated fixture under `tests/fixtures/`.

## Bundle A — `1.41.3` (Maintenance, correctness-first)

Pick 3–6 green fixes per theme from the queues below; each fix is its own PR
with a failing fixture or bounded-time test and lands alone. Start with the
correctness queue; performance entries must carry the measured numbers above.

**Correctness**

1. **Indirect annotation appearance `/Matrix`**: resolve `/Matrix` through
   indirect references before placement (the current path reads only direct
   arrays); pin a widget whose matrix is an indirect array and compare pixels.
2. **Type 1 `seac` accent composition** (verify it is still missing first):
   draw base and accent glyphs through StandardEncoding and add an accented
   glyph to the Type 1 fixture; keep unknown glyph names refused.
3. **Page-label `/P` and `/St` indirect entries**: resolve indirect prefix
   strings and start numbers in `/PageLabels` ranges; pin a generated label
   tree and compare `pageLabels`/`pageLabel` output.
4. **PDF date offset validation**: reject out-of-range timezone offsets
   (`OHH'mm'`, hour > 23 or minute > 59) while retaining valid offset,
   `Z`/`z` and local-date forms; table-driven tests in `src/date.rs`.
5. **XMP named entities**: decode the common XHTML named entity set beyond the
   five XML predefined entities, leaving unknown entities as text; pin the
   cases in `src/metadata.rs` tests.
6. **Form field `/Opt` indirect arrays and inherited `/Q`**: resolve indirect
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
5. **Borrow form field dictionaries while matching names**: avoid cloning
   every field dictionary when locating one named field; measure
   `forms::field`/`forms::fields` median on the form-heavy corpus set.
6. **Avoid page fetch clones in page-box/rotation queries**: reuse resolved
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
5. **Cap `/Names` tree nodes on write at 4096**: verify every write path that
   updates a catalog name tree uses the same bounded traversal as the read
   path; add a bounded write test.
6. **Cap `/Annots` and `/AF` on annotation/form write paths**: refuse an
   `/AcroForm /Fields` or page `/Annots` traversal past 4096 entries before
   copying dictionaries; add a bounded-time fixture for each path.

## Bundle B — `1.42.0` (Features)

Each item is one PR, with a round-trip test and, where wasm-visible,
`check-editing.mjs` coverage and generated TypeScript declarations. Verify the
surface is not already exposed before implementing; replace duplicates with
the next queued item. The bundle needs **10–15 green feature PRs**.

**Catalog and document editing**

1. `setViewerPreferences(preferences)` — write `/ViewerPreferences` booleans
   and names (`DisplayDocTitle`, `FitWindow`, `HideToolbar`, `HideMenubar`,
   `HideWindowUI`, `NonFullScreenPageMode`, `Direction`, `ViewArea`,
   `ViewClip`, `PrintArea`, `PrintClip`, `Duplex`), preserving unrelated
   entries.
2. `setMarked(marked)` — write or clear `/MarkInfo /Marked` and keep the
   rest of `/MarkInfo`.
3. `setOpenActionUri(uri)` — write a catalog `/OpenAction` URI action, with a
   round-trip through `Document::open_action`; keep the page form of
   `setOpenActionPage`.
4. `addNamedDestination(name, page)` — add an explicit destination to the
   catalog `/Names /Dests` tree and return the saved bytes; reject duplicate
   names and out-of-range pages.
5. `removeNamedDestination(name)` — remove one named destination from the name
   tree without disturbing its siblings.
6. `replacePageContent(index, content)` — replace a page's `/Contents` with a
   generated stream and return the saved bytes; preserve resources and boxes.

**Form editing parity**

7. `setFieldReadOnly(field, on)` — named wasm binding over the existing
   `/Ff` read-only flag setter.
8. `setFieldRequired(field, on)` — named wasm binding over the required flag.
9. `setFieldNoExport(field, on)` — named wasm binding over the no-export flag.
10. `setFieldMultiline(field, on)` — named wasm binding over the multiline
    text flag.
11. `setFieldComb(field, on)` — named wasm binding over the comb flag.
12. `setFieldChoiceValues(field, values)` — write a multi-select choice `/V`
    array, clearing it for an empty selection and refusing unknown export
    values.

**Inspection and CLI parity**

13. `pageContentStreams(index)` — wasm binding returning each `/Contents`
    stream's object number and decoded byte length.
14. `documentPermissions()` — wasm binding returning decoded permission flags
    (`print`, `copy`, `modify`, `annotate`, `fill`, `extract`, etc.) with a
    stable object shape.
15. `attachmentDescription(name)` — return `/Desc` and `/AFRelationship` for a
    named embedded file alongside its bytes.

Skip any candidate that is not green by 22:30 CET; the bundle needs at least
10 green feature PRs. If fewer than 10 are green, do not cut `1.42.0`: carry
the work to the next window and close at 24:00.

## Slot 3 — `1.42.1` (Maintenance, conditional)

Only if at least 3 correctness, 3 performance and 3 security PRs from the
next maintenance queue are merged and green by **23:05 CET**, crates.io quota
preflight permits the cut, and `scripts/release.sh` can finish by **23:45
CET**. Carry forward the Bundle A maintenance items that missed the first cut
and the next borrow/no-clone performance targets plus the remaining
stack/entry caps; otherwise skip the slot and close the shift.

## Cut and close

1. Freeze each bundle only when its minimum green PRs are merged; skip a slot
   rather than cutting a thin release.
2. Run the crates.io quota preflight, then
   `scripts/release.sh <version> --theme <theme> --notes <file>`.
3. Verify all five tags, crates.io (`pdf2`, `pdf2-render`, `pdf2-cli`,
   `pdf2-wasm`) and npm at the version, five GitHub releases, docs.rs and the
   Pages `build.json` version and revision.
4. Confirm clean `main` and green CI; stop on the clock at **24:00 CET**.
