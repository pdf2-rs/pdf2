# Shift plan — 2026-12-19 18:49–22:00 CET

Window: **3h11m**, stopping on the local clock at **22:00 CET**. The last cut
was `1.46.1` (maintenance, 2026-12-19 14:33 CET), so this window opens on
**Features**, cut as `1.47.0`, followed by maintenance `1.47.1` with **five**
performance fixes, and a conditional feature cut `1.48.0`. There is no fixed
release-count cap: the cap is crates.io's 20-versions-per-crate / 24-hour limit
and the clock.

| # | Release | Theme | Bundle | Cut target |
|---|---|---|---|---|
| 1 | `1.47.0` | Features | 10 features, one PR each | 19:55 CET |
| 2 | `1.47.1` | Maintenance | 3 correctness + **5 performance** + 3 security, one PR each | 21:05 CET |
| 3 | `1.48.0` | Features (conditional) | 10 fresh features, one PR each; only if green by 21:25 and the cut can finish by 21:50 | 21:30 CET |

Rules carried over:

- Releases are themed and serialized. A feature release carries only features
  (10–15, one PR each); a maintenance release carries 3–6 correctness, **5–6
  performance** and 3–6 security fixes (one PR each), with no `Added` entries.
  No thin or mixed releases; a slot missing its minimum bundle is skipped and
  carried to the next window.
- Every performance change reports measured before/after numbers in the commit
  message, PR body and `CHANGELOG.md`: workload, command, machine, repetitions
  (median). A change without numbers, or one missing its ≥10% target metric,
  does not merge. Output must stay byte-identical, `pdf2-bench --check` stays
  within 10% tolerance, and the corpus aggregate must not regress.
- crates.io quota preflight before every cut: fewer than 20 versions per crate
  in the trailing 24 hours. At 18:49 CET the trailing window holds 11 versions
  (`1.41.3`–`1.46.1`); `1.41.3` rolls off at 19:18, `1.42.0` at 19:58 and
  `1.42.1` at 21:02. Three cuts reach at most 12 trailing versions; re-check
  before each cut.
- `scripts/release.sh <version> --theme <theme> --notes <file>` performs the
  mechanical release: version bump, `cargo gate --full`, release PR, main CI
  and Pages wait, five tags one per push, and verification from crates.io,
  npm, GitHub releases, docs.rs and the deployed Pages `build.json`.
- New hand-written files stay at 500 lines or fewer; legacy files never grow
  past their `docs/file-lengths.tsv` allowance. Wasm-touching PRs re-measure
  npm and demo bundle budgets in `docs/PERFORMANCE.md` and record the figures.
- Never commit private PDFs or filenames; use generated fixtures under
  `tests/fixtures/` and opaque IDs for local corpus measurements.
- Stop on the local clock at **22:00 CET**; leave any unfinished work on its
  branch.

## Phase 0 — baseline and preflight (18:49–19:00 CET)

1. Confirm `main` is clean at `01f6700`, `cargo run -q -p xtask -- versions`
   agrees, and the latest `main` CI run is green.
2. Re-check the crates.io trailing window for `pdf2`, `pdf2-render`,
   `pdf2-cli` and `pdf2-wasm`; record the count in the shift log.
3. Verify candidate surfaces are absent on `main` before opening a feature PR;
   replace a duplicate with the next candidate.

## Bundle A — `1.47.0` (Features)

Each item is one PR, with a round-trip test and, where wasm-visible,
`check-editing.mjs` coverage.

1. `documentOutlineDepth()` — maximum nesting depth of the outline tree,
   library and wasm; test nested and absent outlines.
2. `outlineTitles()` — flat depth-first list of outline titles, library and
   wasm; test nested titles.
3. `namedDestinationNames()` — sorted names of all named destinations,
   library and wasm; test plain `/Dests` and name-tree entries.
4. `formFieldCount()` — number of AcroForm fields, library and wasm; test a
   multi-field fixture and a document without forms.
5. `formFieldNames()` — fully-qualified AcroForm field names in document
   order, library and wasm; test nested names.
6. `pagePieceCount(index)` — number of `/PieceInfo` application entries,
   library and wasm; test present and absent pages.
7. `documentPartCount()` — number of PDF 2.0 `/DPartRoot` nodes, library and
   wasm; test nested parts and absence.
8. `addUriLinkAnnotation(index, rect, uri)` — add a `/Link` annotation with a
   `/URI` action; library edit, wasm binding and smoke test.
9. `clearDocumentLanguage()` — remove the catalog `/Lang` entry; library edit,
   wasm binding and round-trip test.
10. `setOpenActionDestination(name)` — point `/OpenAction` at an existing named
    destination and refuse unknown names; library edit, wasm binding and test.

Backup candidates: `pageHasPieceInfo(index)`, `pageMediaBoxWidth(index)` and
`clearPageTransition(index)`.

## Bundle B — `1.47.1` (Maintenance)

Pick **3 correctness + 5 performance + 3 security** fixes, one PR each.
Performance targets are buffered CLI output on generated workloads with
byte-identical output: `pdf2 forms`, `pdf2 field-choices`, `pdf2 extensions`,
`pdf2 geospatial` and `pdf2 measurements`; replace a target that cannot reach
≥10% with `pdf2 glyphs`, `pdf2 spans` or `pdf2 metadata-fields`.

**Correctness**

1. Resolve an indirect page-tree `/Count` before comparing
   `declared_page_count`, matching the page tree reader.
2. Reject a non-boolean `/MarkInfo /Marked` value on read or write instead of
   silently treating it as false.
3. Preserve existing `/Trans` keys when setting only the style and duration,
   or reject the replacement cleanly; cover an existing `/Di` entry.

**Performance** (report before/after medians, ≥10% on the named metric)

1. Buffer `pdf2 forms` text output with one writer.
2. Buffer `pdf2 field-choices` text output with one writer.
3. Buffer `pdf2 extensions` text output with one writer.
4. Buffer `pdf2 geospatial` text output with one writer.
5. Buffer `pdf2 measurements` text output with one writer.

**Security**

1. Cap page-label tree `/Kids` array length before recursion.
2. Cap `/PageLabels` `/Nums` resolved array length before pair iteration.
3. Cap catalog `/Names` dictionary entries before reading child trees.

## Bundle C — `1.48.0` (Features, conditional)

Ten fresh features drawn from the backup queue and remaining untested reader
surfaces (piece-info presence, page-transition clear, form field flags summary,
page label range count, annotation URI edits, document part helpers). Only cut
when ten green feature PRs are merged by 21:25 and the clock permits the full
release script.

## Execution

- One branch and PR per item, squash-merged only after required checks are
  green.
- Re-check quota before each cut, write the release notes file, and run
  `scripts/release.sh <version> --theme <theme> --notes <file>`.
- Verify every release from the registries, the GitHub release list, docs.rs
  and the deployed demo `build.json`.
- Stop on the clock at **22:00 CET**; report releases, measurements and any
  carried work.
