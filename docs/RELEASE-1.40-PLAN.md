# Shift plan — 2026-12-18 12:47–20:00 CET

Window: **7h13m**, stopping on the local clock at 20:00 CET. Last cut:
`1.39.1` (maintenance, 2026-12-18 11:48 CET). The next window opens on
**Features**; the shift is capped at **3 releases**, with at least one
maintenance-only release.

| # | Release | Theme | Bundle | Target |
|---|---|---|---|---|
| 1 | `1.40.0` | Features | 10–15 features, one PR each | 16:00 CET |
| 2 | `1.40.1` | Maintenance | 3–6 correctness + 3–6 performance + 3–6 security fixes, one PR each | 18:15 CET |
| 3 | `1.41.0` | Features | Conditional: only if 10+ green feature PRs are ready by 19:00 CET and the cut completes by 19:30 CET | 19:30 CET |

Rules carried over:

- Feature releases are minor and bundle **10–15 features**, each in its own
  pull request; maintenance releases are patch and carry **3–6 fixes per
  theme** (Correctness, Performance, Security), each fix in its own pull
  request. No features in a maintenance release, and no maintenance entries in
  a feature release.
- A slot with fewer than the required green pull requests is skipped; its work
  moves to the next window. No thin release.
- crates.io quota preflight before each cut; releases stay capped at 3 for the
  shift.
- Every release runs `scripts/release.sh`, which bumps the group version, runs
  `cargo gate --full`, merges the release PR, waits for `main` CI and Pages,
  pushes the five tags one per push, and verifies crates.io, npm, GitHub
  releases, docs.rs and the deployed demo.
- The file-length gate is part of `cargo gate`: new hand-written files stay at
  500 lines or fewer, and legacy files never grow past their
  `docs/file-lengths.tsv` allowance. Wasm-touching PRs re-measure the npm and
  demo bundles against the budgets in `docs/PERFORMANCE.md`.
- Stop on the local clock at 20:00 CET regardless of branch state.

## Bundle A — `1.40.0` (Features)

Each item is a small library write method plus its wasm binding, one per PR,
with a round-trip test and `check-editing.mjs` coverage. The remaining
candidates below need at least 10 green feature PRs by 15:15 CET.

**Page and document structure editing**

1. `movePage(from, to)` — reorder a page within its parent's `/Kids` array;
   finishes the skipped item from the previous feature bundle.
2. `duplicatePage(index)` — clone the page dictionary into a new object and
   insert it after the original, incrementing ancestor `/Count`s.
3. `removeAttachment(name)` — remove a named entry from `/EmbeddedFiles`,
   including a nested name-tree path, without disturbing sibling files.
4. `setPageTabOrder(index, order)` — write page `/Tabs` (`R`, `C`, `S`, `A`) or
   clear it.
5. `setPageDuration(index, seconds)` — write or clear page `/Dur` for automatic
   page advance.
6. `setDocumentPageMode(mode)` — write catalog `/PageMode` from the six standard
   modes (`UseNone`, `UseOutlines`, `UseThumbs`, `FullScreen`, `UseOC`,
   `UseAttachments`).
7. `setDocumentPageLayout(layout)` — write catalog `/PageLayout` from the six
   standard layouts.
8. `clearMetadata()` — remove catalog `/Metadata`; `hasMetadata` becomes false
   after reopen.

**Form editing**

9. `setFieldPassword(field, on)` — set or clear the field `/Ff` password bit.
10. `setFieldEditable(field, on)` — set or clear the choice combo-box editable
    bit.
11. `setFieldMultiSelect(field, on)` — set or clear the choice multi-select
    bit.

Every write returns the incrementally saved PDF as `Uint8Array` through
`editing.rs`. Invalid values, direct pages, out-of-range indexes and unknown
field names return an error without mutating the input document. Skip any
candidate that is not green by 15:15 CET; the bundle needs at least 10 green
feature PRs.

## Bundle B — `1.40.1` (Maintenance)

Pick 3–6 green fixes per theme from the queue below; each fix carries a
failing fixture or bounded-time test and lands alone.

**Correctness**

1. **XMP named entities and CDATA**: decode the XML named entity set in
   `metadataFields` and read text inside `<![CDATA[…]]>` sections; pin the
   entity and CDATA cases in `src/metadata.rs` tests.
2. **PDF date leap-day and month range validation**: reject impossible dates
   (`2026-02-30`, `2026-13-01`) in `src/date.rs` while keeping valid offsets and
   lowercase `z`, with table-driven tests.
3. **Annotation `/Rect` normalisation**: accept rectangles whose coordinates
   are reversed and compute appearance placement from the normalised box; pin
   a reversed-rect appearance fixture.
4. **Embedded file `/UF` fallback**: fall back to `/F` when `/UF` is absent or
   not a string in attachment listings and extraction; pin both orderings with
   a generated attachment fixture.

**Performance**

1. **Borrow outline dictionaries during traversal**: stop cloning each
   outline item dictionary while walking `/First`/`/Next`; existing outline
   tests and the benchmark budget must stay within tolerance.
2. **Pre-size link and annotation result vectors**: reserve from the `/Annots`
   array length before filtering links/annotations instead of growing per
   entry; corpus output unchanged.
3. **Avoid repeated page dictionary fetches in `associated_files`**: read page
   `/AF` entries from already-fetched page dictionaries rather than fetching
   each page again.

**Security**

1. **Cap form field traversal on the write path**: apply the read-side 64-level
   `/Parent` depth and 4096 sibling cap to `set_text`, `set_default`,
   `set_button` and the flag setters; add a cyclic/deep field fixture with a
   bounded-time assertion.
2. **Cap `/PageLabels` range count**: refuse more than 4096 ranges in
   `set_page_labels` before sorting and writing; add a bounded-time test.
3. **Cap inline-image operands in extraction and rendering**: bound accumulated
   `BI` dictionary and continuation tokens at 4096 so an inline image cannot
   grow an unbounded operand vector; add an over-limit fixture.

## Slot 3 — `1.41.0` (Features, conditional)

Only if at least 10 feature PRs from the next queue are green by 19:00 CET and
`scripts/release.sh` can finish the cut by 19:30 CET. The queue is the next
wasm editing/inspection parity batch (remaining field setters such as
`setFieldMaxLength`, page transition/display metadata, and remaining
inspection helpers), each with its own PR and test. Otherwise skip the slot
and carry the work to the next window.

## Close — 20:00 CET

Verify clean `main`, green CI, all four crates and npm at the final version,
five GitHub releases per cut, docs.rs, and the Pages `build.json` version and
revision; stop on the local clock.
