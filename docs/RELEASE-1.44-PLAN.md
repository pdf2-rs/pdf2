# Shift plan — 2026-12-19 11:37–16:00 CET

Window: **4h23m**, stopping on the local clock at **16:00 CET**. The last cut
was `1.44.0` (features, 2026-12-19 09:42 CET), so this window opens on
**Maintenance**, cut as `1.44.1`, followed by features `1.45.0`, maintenance
`1.45.1`, and a conditional feature cut `1.46.0`. There is no fixed
release-count cap: the cap is what fits under crates.io's 20-versions-per-crate
/ 24-hour limit and what the clock allows.

| # | Release | Theme | Bundle | Cut target |
|---|---|---|---|---|
| 1 | `1.44.1` | Maintenance | 3–6 correctness + 3–6 performance + 3–6 security, one PR each | 13:00 CET |
| 2 | `1.45.0` | Features | 10–15 features, one PR each | 14:10 CET |
| 3 | `1.45.1` | Maintenance | 3–6 correctness + 3–6 performance + 3–6 security, one PR each | 15:00 CET |
| 4 | `1.46.0` | Features (conditional) | 10–15 fresh features, one PR each; only if a complete green bundle is ready by 15:20 and the cut can finish by 15:50 | 15:30 CET |

Rules carried over:

- Releases are themed and serialized. A feature release carries only features
  (10–15, one PR each); a maintenance release carries 3–6 correctness, 3–6
  performance and 3–6 security fixes (one PR each), with no `Added` entries.
  No thin or mixed releases; a slot missing its minimum bundle is skipped and
  carried to the next window.
- Every performance change reports measured before/after numbers in the commit
  message, PR body and `CHANGELOG.md`: workload, command, machine, repetitions
  (median). A change without numbers, or one missing its ≥10% target metric,
  does not merge. Output must stay byte-identical, `pdf2-bench --check` stays
  within 10% tolerance, and the corpus aggregate must not regress.
- crates.io quota preflight before every cut: fewer than 20 versions per crate
  in the trailing 24 hours. At 11:37 CET the trailing window holds **12**
  versions (`1.39.1`–`1.44.0`); `1.39.1` rolls off at 11:39 CET, `1.40.0` at
  14:22 CET and `1.40.1` at 15:13 CET. Four cuts reach at most 16 trailing
  versions, leaving headroom; re-check before each cut.
- `scripts/release.sh <version> --theme <theme> --notes <file>` performs the
  mechanical release: version bump, `cargo gate --full`, release PR, main CI
  and Pages wait, five tags one per push, and verification from crates.io,
  npm, GitHub releases, docs.rs and the Pages `build.json`.
- New hand-written files stay at 500 lines or fewer; legacy files never grow
  past their `docs/file-lengths.tsv` allowance. Wasm-touching PRs re-measure
  npm and demo bundle budgets in `docs/PERFORMANCE.md` and record the figures.
- Never commit private PDFs or filenames; use generated fixtures under
  `tests/fixtures/` and opaque IDs for local corpus measurements.
- Stop on the local clock at **16:00 CET**; leave any unfinished work on its
  branch.

## Phase 0 — baseline and preflight (11:37–11:45 CET)

1. Confirm `main` is clean at `ee1d0c7` and the latest `main` CI run is green.
2. Re-check the crates.io trailing window for `pdf2`, `pdf2-render`,
   `pdf2-cli` and `pdf2-wasm`; record the count in the shift log.
3. Record the baseline before performance edits: the synthetic workloads
   named in Bundle C and `cargo run --release -p pdf2-bench -- --check`.
4. Verify candidate surfaces are absent on `main` before opening a feature PR;
   replace a duplicate with the next candidate.

## Bundle A — `1.44.1` (Maintenance)

Pick **3–6 green fixes per theme**; each fix is its own PR with a regression
test and measured numbers for performance work.

**Correctness**

1. **Indirect annotation `/F` on the edit path**: `set_page_annotation_hidden`
   reads `/F` directly, so an indirect flag integer loses its other bits; resolve
   the value and preserve every bit.
2. **Normalise annotation rectangle edits**: `set_page_annotation_rect` and
   `add_link_annotation` write the rectangle as given even though the edit
   contract promises a normalised rectangle; normalise corners and verify with
   an inverted-rect round trip.
3. **Reject unknown `/PageLabels /S` styles**: the reader falls back to decimal
   numbering for an unknown style name; return `Error::Malformed` and keep the
   five standard styles working.

**Performance** (report before/after medians, ≥10% on the named metric)

1. **Buffer `pdf2 outlines` output**: replace per-line `println!` with one
   buffered writer in the non-JSON path; measure a generated large-outline
   document and keep output byte-identical.
2. **Buffer `pdf2 annotations` output**: buffered writer for the long listing;
   measure a generated annotation-heavy document, output byte-identical.
3. **Buffer `pdf2 destinations` output**: buffered writer for named-destination
   listings; measure a generated name-tree document, output byte-identical.
4. **Borrow outline-item dictionaries during traversal**: avoid cloning every
   outline dictionary while walking `/First`/`/Next`; measure a generated
   outline with large item dictionaries and verify output equality.

**Security**

1. **Cap marked-content body nesting in rendering**: `scan_marked_content_body`
   counts nested `BDC`/`BMC` without a ceiling; cap it at `MAX_SAVED_STATES`
   and report rather than scanning unbounded nesting.
2. **Cap ViewerPreferences name/string lengths**: name-valued preferences have
   no 4096-byte cap like the catalog readers; refuse oversized values.
3. **Cap form choice option string lengths**: `/Opt` entries clone arbitrary
   string lengths; cap each option value at 4096 bytes with a bounded test.

## Bundle B — `1.45.0` (Features)

Each item is one PR with a round-trip test and `check-editing.mjs` coverage
where wasm-visible. The bundle needs **10–15 green feature PRs** by 13:45 CET.

1. `namedDestination(name)` — public library and wasm reader for one named
   destination, hiding the private lookup helper and pinning direct and
   indirect name trees.
2. `hasNamedDestination(name)` — boolean reader over the same bounded direct
   lookup.
3. `addNamedDestination(name, page)` — add an explicit `/Dest` array entry to
   the catalog `/Names /Dests` tree; refuse duplicates and out-of-range pages.
4. `removeNamedDestination(name)` — remove one destination from the name tree
   without disturbing siblings.
5. `clearNamedDestinations()` — remove the catalog `/Names /Dests` tree while
   preserving unrelated name trees.
6. `renameNamedDestination(old, new)` — replace one key in place; refuse
   collisions and missing names.
7. `pageWidgets(index)` — return widget annotations as `{object, rect, contents,
   flags}` entries using the bounded annotation traversal.
8. `pageContentStreamCount(index)` — return the number of `/Contents` streams
   on a page.
9. `pageHasContent(index)` — boolean wrapper over the page's `/Contents`.
10. `setFieldChoiceValues(field, values)` — write a multi-select choice `/V`
    array, clear for an empty selection and refuse unknown export values.
11. `removeField(field)` — remove one form field from the AcroForm `/Fields`
    tree and its page widget references without disturbing siblings.
12. `pageResourceCount(index)` — count the page's effective `/Resources`
    entries using the inherited resource dictionary.

Backup candidates: `pageHasResources(index)`, `documentOutlineCount()`,
`pageWidgetRect(index, widgetIndex)`.

## Bundle C — `1.45.1` (Maintenance, conditional on time)

Pick 3+ fixes per theme from the remaining queue; each owns its PR:

- **Correctness**: indirect `/F` on form widget flag writes; `/Contents` edit
  preserving indirect `/Annots`; PDF date timezone separator validation;
  indirect annotation `/Rect` normalisation on read.
- **Performance**: buffered `pdf2 links` output; buffered `pdf2 text` output;
  pre-size `Document::annotations` from `/Annots` lengths; borrow page
  dictionaries in `associated_files`.
- **Security**: cap name-tree key lengths in named destinations; cap
  `/ViewerPreferences` string values; cap page-dictionary entries in page
  property readers; bound marked-content token scans.

## Bundle D — `1.46.0` (Features, conditional)

Only if at least 10 fresh feature PRs are green by **15:20 CET**,
`1.45.1` has finished publishing, and quota permits. Candidate queue:
`documentOutlineCount()`, `pageHasResources(index)`, `pageWidgetRect`,
`pageRotation` aliases, `clearNamedDestination` variants, remaining form
choice helpers and annotation summary readers. Skip duplicates and carry
unfinished work.

## Cut and close

1. Freeze each bundle only when its minimum green PRs are merged; skip a slot
   rather than cutting thin.
2. Run the crates.io quota preflight, then `scripts/release.sh`.
3. Verify all five tags, crates.io crates, npm package, GitHub releases,
   docs.rs and the Pages `build.json` version/revision.
4. Confirm clean `main` and green CI; stop on the clock at **16:00 CET**.
