# Shift plan — 2026-12-28 23:00–2026-12-29 09:00 CET

Window: **10 hours**, stopping on the local clock at **09:00 CET**. Last release:
`1.83.1` (maintenance, 2026-12-27 14:40 CET). The open release is `1.84.0` on the
**Features** theme: additive features (one capability per PR), two measured
performance PRs and clean-code consolidation. After `1.84.0`, the loop returns to
**correctness → clean code → performance**, then the next feature release,
repeating without merging mixed themes.

## State at start

- `main` was clean at `de666594`, version `1.83.1`; all five `1.83.0`/`1.83.1`
  artefacts were verified.
- Stale draft PR `#1576` (OpenType Arabic/Devanagari) was closed: it conflicted
  with main, measured 3,954,626 B npm gzip over the then-current 3,624,960 B
  budget, and stayed correctness-blocked on multiword RTL. Its branch was
  removed; clean stale worktrees and patch-equivalent local branches were pruned.

## `1.84.0` feature queue — twelve shipped

All shipped features were additive and absent on `de666594`; each has focused
tests and docs/FEATURES evidence.

1. Inline `/JPXDecode` and `/JBIG2Decode` images, feature-gated by `jpx`/`jbig2`,
   with codec-completion `EI` scanning (`#1664`).
2. FDF form-data export/import (`FormData::to_fdf`/`from_fdf`), CLI
   `export-form-data`/`import-form-data --format fdf`, and wasm bindings
   (`#1663`).
3. Image-page authoring (RGB8, Gray8, JPEG) on `DocumentBuilder` and
   `MutableDocument`, CLI `add-image-page`, and wasm bindings (`#1665`).
4. Annotation `/Measure` and geospatial read/authoring, CLI and wasm parity
   (`#1666`).
5. Document encryption-handler details (`EncryptionInfo`), CLI `info --json`
   and wasm `encryptionInfo()` (`#1667`).
6. Optional-content group `/Usage` read/authoring, CLI and wasm parity
   (`#1668`).
7. `MacExpertEncoding` (Annex D.4) with expert Adobe Glyph List names (`#1671`).
8. Optional-content configuration `/Order`, `/RBGroups`, `/ListMode` and
   `/Locked` read/authoring (`#1669`).
9. Embedded font-program extraction (`page_font_program`, CLI `fonts --extract`,
   wasm `pageFontProgram`) (`#1673`).
10. Page `/Thumb` read/extract and RGB authoring/clear in core, CLI and wasm
    (`#1672`).
11. Page image-data extraction including inline images, CLI
    `images --extract`, wasm `pageImageData` (`#1674`).
12. Text-annotation icon (`/Name`) and `/Open` state read/authoring (`#1675`).

**Deferred:** PR `#1676` (`/GoToE` and `/GoToDp` actions) was closed before the
cut: adding variants to the exhaustive public `ActionDetail` enum (or marking it
`#[non_exhaustive]`) is a semver breaking change rejected by `cargo-semver-checks`,
so it needs a planned major/enum-extension line rather than the 1.84 minor. The
worker's branch was removed with the PR; no mixed semver break entered 1.84.0.

## Measured performance PRs (the two allowed)

1. `#1661` — wasm `search`/`searchTexts` share one-entry `Rc` caches (and
   `searchMatches`/`searchMatchDetails` separately): paired `book.pdf` `"the"`
   **0.118 → 0.011 ms**, `text.pdf` `"line"` **0.020 → 0.002 ms**, outputs
   identical; npm +370 B gzip, demo −2,437 B; budgets unchanged at that point.
2. `#1662` — renderer resource sub-dictionary borrowing for `cs`/`gs`/pattern/
   shading: combined 20,000-op probe **17,052,676 → 362,676 allocations** and
   **423.460 → 15.222 ms**, RGBA hash unchanged; indirect variants identical.

## Clean-code pass

`#1670` removed stale `#[allow(dead_code)]` suppressions and dummy code, refreshed
cached page-limit docs, and shared page-label rule loading and search match
slicing with exact output preserved (234 lib tests + 113 focused tests). The same
increase in `docs/OBJECTIVES.md` status rows was kept in sync with every feature
PR (211 status rows / 180 shipped at the final 1.84.0 tree).

## Release outcome

`1.84.0` was released from `9126c94de8dac2fc636ad321e4fe5dbe75856610`
(`chore: prepare the 1.84.0 release (#1677)`) through `scripts/release.sh` after
a green `cargo gate --full`, green release PR and post-merge `main` CI, and the
five tagged publish workflows. The release script verified all four crates on
crates.io, npm `pdf2-wasm`, all five GitHub releases, docs.rs and the live Pages
`build.json`.

The full gate measured the npm bundle at **3,631,687 B gzip** (ceiling
**3,665,920**, 34,233 B headroom) and the demo at **3,773,602 B gzip** (ceiling
**3,819,520**, 45,918 B headroom); the two 1.84 wasm features had stepped the
ceilings from 3540/3690 KiB to **3580/3730 KiB** in `#1668` after the OC-usage CI
measured 3,626,130 B npm gzip. Smoke budgets remained 525/535 KiB with measured
browser **534,965** and WASI **545,332** gzip bytes.

## `1.84.1` maintenance outcome

The maintenance cycle landed eleven PRs after `1.84.0` — correctness `#1684`
(URI fragment parameters), `#1681` (`/EFF` identity shortcuts) and `#1685`
(optional-content layout pruning); clean code `#1688` (borrowed page-property
readers); performance `#1679` (report notes/merges), `#1680` (wasm page
accessors), `#1686` (solid-dash strokes) and `#1689` (canonical generation
lookups); security `#1682` (CID width bounds), `#1683` (canonical cache
generations) and `#1687` (recovery object-stream decode budget). The first
1.84.1 gate caught a real `pages-1000` regression from `#1683` (duplicate
`canonical_id` BTreeMap lookups); `#1689` fixed it with a raw-id cache-hit fast
path, single canonicalisation per fetch and a sorted generation table.

`1.84.1` was released from `c10b8c0fab0ee55302ae9240ad5e632a1c11a0af`
(`chore: prepare the 1.84.1 release (#1690)`) through `scripts/release.sh` after
a green `cargo gate --full`, green release PR and post-merge `main` CI, and the
five tagged publish workflows. The release script verified all four crates on
crates.io, npm `pdf2-wasm`, all five GitHub releases, docs.rs and the live Pages
`build.json`. The final gate measured npm **3,646,034 B gzip** (ceiling
**3,696,640**, 50,606 B headroom), demo **3,784,424 B gzip** (ceiling
**3,840,000**, 55,576 B headroom), browser smoke **536,846 B gzip** (ceiling
**542,720**) and WASI smoke **547,264 B gzip** (ceiling **552,960**), with
benchmarks within the 10% gate (`pages-1000.pages_s` 654,940; `read_mb_s` 57.4;
`text_pages_s` 558,061).

## Next cycle

The maintenance rotation (correctness → clean code → performance, plus the
security batch) is complete; the next window is a **feature** release, then the
loop returns to correctness → clean code → performance, repeating. Each
performance claim carries measured before/after numbers; each release keeps the
group version and semver-clean API rule intact.
