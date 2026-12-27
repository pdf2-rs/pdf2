# Shift plan — 2026-12-27 09:00–16:00 CET

Window: **7 hours**, stopping on the local clock at **16:00 CET**. Last release:
`1.82.1` (maintenance, 2026-12-27 02:14 CET). The next window opens on
**Features**, cut as `1.83.0` from at least ten substantial feature PRs, then a
dedicated maintenance-only `1.83.1` if a complete 3–6 correctness + 3–6
performance + 3–6 security batch is green with quota headroom before the cutoff.

| # | Release | Theme | Bundle | Cut target |
| --- | --- | --- | --- | --- |
| 1 | `1.83.0` | Features | 10–15 feature PRs, one capability each | 13:30 CET |
| 2 | `1.83.1` | Maintenance (conditional) | 3–6 correctness + 3–6 performance + 3–6 security fixes, one PR each | 15:30 CET |

## `1.83.0` feature queue

All twelve candidates were absent on `main` at `d680807c`; each is additive and
has its own PR and focused tests. The feature bundle ships the ten (or more)
that pass the exact-copy gate and PR CI; any unfinished item carries forward.

1. CLI page-content editing: `replace-page-content`, `append-page-content`,
   `prepend-page-content`, `clear-page-content` over the existing
   `MutableDocument` operations.
2. CLI annotation flattening: `flatten-annotations` over
   `flatten_page_annotations` / `flatten_all_annotations`.
3. CLI multi-range page labels: `set-page-labels --ranges` JSON array applied
   through `set_page_labels`.
4. CLI attachment lifecycle: update/remove document and page attachments over
   the existing attachment API.
5. Annotation colour editing parity: stroke/interior colour editing on the
   missing CLI and wasm surfaces.
6. `MutableDocument::add_text_page`: append a Unicode text page to an opened
   PDF using the existing builder text-page/font path, exposed to CLI and wasm.
7. Render page region: additive renderer region entry points and CLI
   `render --region`, with region pixels equal to the full render crop.
8. Structured page image/font inventory in core and wasm, reusing the existing
   bounded CLI inspection logic.
9. Form data export/import with JSON round trip and atomic import.
10. `DocumentBuilder` annotation authoring for new documents (link + markup or
    shape annotations), with wasm builder bindings where ready.
11. wasm `PdfBuilder` encryption wrapper over `DocumentBuilder::encrypt`.
12. wasm `PdfBuilder` linearized save wrapper over
    `DocumentBuilder::save_linearized`.

## Rules carried over

- Feature releases bundle 10–15 substantial features, one capability per PR;
  maintenance releases are patch and carry 3–6 fixes per maintenance theme,
  one fix per PR, with no `Added` entries.
- No thin release: a slot with fewer than the required green PRs skips and its
  work carries forward.
- `cargo gate --full` and PR/post-merge CI green before the cut; crates.io quota
  preflight before the cut; all five artefacts publish and are verified from the
  registries, GitHub releases, docs.rs and Pages.
- Every feature documents its public surface and evidence; no standalone
  correctness/performance/security fix rides in the features release.
