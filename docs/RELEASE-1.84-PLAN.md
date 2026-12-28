# Shift plan — 2026-12-28 23:00–2026-12-29 09:00 CET

Window: **10 hours**, stopping on the local clock at **09:00 CET**. Last release:
`1.83.1` (maintenance, 2026-12-27 14:40 CET). The open release is `1.84.0` on the
**Features** theme: at least ten substantial additive features, one capability
per PR, at most two measured performance PRs, and clean-code consolidation.
After `1.84.0`, the loop returns to **correctness → clean code → performance**,
then the next feature release, repeating without merging mixed themes.

## State at start

- `main` is clean at `de666594`, version `1.83.1`; all five `1.83.0`/`1.83.1`
  artefacts are verified.
- Stale draft PR `#1576` (OpenType Arabic/Devanagari) is closed: it conflicted
  with main, measured 3,954,626 B npm gzip over the current 3,624,960 B budget,
  and stayed correctness-blocked on multiword RTL. Its branch was removed;
  clean stale worktrees and patch-equivalent local branches were pruned.

## `1.84.0` feature queue

All candidates are additive and absent on `de666594`; each ships with focused
tests and docs/FEATURES evidence. `#1576` is not revived in this window.

1. Inline `/JPXDecode` and `/JBIG2Decode` images through the existing inline
   image path, feature-gated by `jpx`/`jbig2` with pixel parity against XObject
   decodes.
2. FDF form-data export/import: `FormData::to_fdf`/`from_fdf`, CLI
   `export-form-data --format fdf` / `import-form-data --format fdf`, wasm
   counterparts, bounded strict subset with atomic refusals.
3. Image-page authoring: RGB8, Gray8 and JPEG image pages on `DocumentBuilder`
   and `MutableDocument`, CLI `add-image-page`, and wasm builder/document
   bindings.
4. Annotation `/Measure` authoring: rectilinear and geospatial measures on
   annotations, shared object builders, CLI and wasm setters/readers.
5. Optional-content group `/Usage` dictionary read and authoring (View/Print/
   Export states, creator/language/page-element metadata) with renderer
   visibility unchanged.
6. Optional-content configuration `/Order`, `/RBGroups`, `/ListMode` and
   `/Locked` layout entries, bounded recursive model, CLI and wasm parity.
7. Page `/Thumb` thumbnail read/extract and RGB authoring/clear with CLI and
   wasm bindings; linearized refusal for thumbnails stays explicit.
8. `/GoToE` and `/GoToDp` actions in the shared action model, reader, writer,
   CLI JSON and wasm action objects.
9. `MacExpertEncoding` (Annex D.4) table and named-encoding selection for
   extraction/rendering.
10. Embedded font-program extraction from `/FontFile`/`/FontFile2`/
    `/FontFile3` including composite descendants, with CLI and wasm extraction.
11. Page-wide image data extraction including inline images, indexed to match
    `page_images`, with encoded/decoded distinction, CLI and wasm parity.
12. Document encryption-handler details (version, revision, key length,
    `/EncryptMetadata`, cipher names, crypt-filter names) via core/CLI/wasm.
13. Text-annotation icon (`/Name`) and `/Open` state read/write, CLI and wasm
    parity, preserving existing annotation content/appearance.

Stretch, only if the queue above is integrated and verified: ExtGState
`/TR`/`/TR2` transfer functions, scheduled last because it touches rendering
hot paths.

## Measured performance PRs (the two allowed)

1. `perf(wasm): cache search results for search/searchTexts` — one-entry `Rc`
   cache on the immutable `PdfDocument`, sharing search work between `search`
   and `searchTexts` (and optionally `searchMatches`).
2. `perf(render): borrow resource sub-dictionaries in cs/gs/scn/sh handlers` —
   stop cloning `/ColorSpace`, `/ExtGState`, `/Pattern` and `/Shading`
   dictionaries per operator; share borrowed resource helpers with the 1.83.1
   font lookup. Both report measured before/after numbers, workload, host and
   repetitions in PR and changelog; output must be byte-identical.

## Clean-code pass

Fold clean-code fixes into the feature/performance PRs where they touch the
same code, and keep a small dedicated chore if needed: remove stale
`#[allow(dead_code)]` suppressions and dummy code, normalise stale doc claims,
and de-duplicate repeated page-label/search helpers without changing output.
Every file stays within its `docs/file-lengths.tsv` allowance.

## Release and continuation

- Integrate each PR green, run the focused tests plus `cargo gate --full` on the
  integrated tree, prepare and merge the `1.84.0` release PR, then run
  `scripts/release.sh 1.84.0 --theme features --notes …` and verify all five
  registries/artefacts plus docs.rs and Pages from the released state.
- After the feature cut, the next cycle runs **correctness → clean code →
  performance** (the maintenance discipline with measured numbers wherever a
  performance claim is made), then the next feature window; repeat. Record the
  queue and verified outcomes in the next plan before starting.
