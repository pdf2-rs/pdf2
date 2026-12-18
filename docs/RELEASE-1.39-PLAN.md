# Shift plan — 2026-12-18 08:20–14:00 CET

Window: **5h40m**, stopping on the local clock at 14:00 CET. Last cut:
`1.38.0` (features, 2026-12-18 02:47 CET). The next window opens on
**Maintenance**; the shift is capped at **3 releases**, with at least one
maintenance-only release.

| # | Release | Theme | Bundle | Target |
|---|---|---|---|---|
| 1 | `1.38.1` | Maintenance | 3–6 correctness + 3–6 performance + 3–6 security fixes, one PR each | 09:45 CET |
| 2 | `1.39.0` | Features | 10–15 features, one PR each | 12:00 CET |
| 3 | `1.39.1` | Maintenance | Conditional: only if 3+3+3 green maintenance PRs are ready by 13:00 CET | 13:30 CET |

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
- Stop on the local clock at 14:00 CET regardless of branch state.

## Bundle A — `1.38.1` (Maintenance)

Pick 3–6 green fixes per theme from the queue below; each fix carries a
failing fixture or bounded-time test and lands alone.

**Correctness**

1. **DCT colour-key `/Mask`** (`8.9.6.4`): apply an array `/Mask` to a
   `/DCTDecode` image instead of refusing it by name; compare masked pixels in
   a generated `dct-colour-key.pdf` against the key's ranges and keep the
   unmasked DCT output byte-identical.
2. **Type 1 `seac` accent composition**: draw the base and accent glyphs
   named by `seac` through the font's StandardEncoding instead of dropping the
   glyph; add an accented glyph to `tests/fixtures/type1.pdf`.
3. **Type 1 `callothersubr` flex**: implement the flex OtherSubrs operators
   (1–3) so flex glyphs draw; keep unknown OtherSubrs refused by name and pin
   a flex glyph in the Type 1 fixture.
4. **XMP numeric character references**: decode decimal and hexadecimal
   references (`&#…;`, `&#x…;`) in `metadataFields`; pin both forms and an
   invalid reference in `src/metadata.rs` tests.

**Performance**

1. **Borrow annotation and link data**: stop cloning page dictionaries and
   annotation arrays while collecting `Document::annotations` and
   `Document::links`; existing fixtures and goldens must stay identical.
2. **Resolve page boxes and rotation from one lookup**: avoid re-fetching and
   cloning the page dictionary for each box/rotation query; pin the same
   `PageBoxes` values and check `pdf2-bench` stays inside the committed
   tolerance.
3. **Pre-size extraction spans and glyph buffers**: reserve from the decoded
   line/glyph counts instead of growing per token; `tests/content.rs` and the
   benchmark budget must be unchanged or better.

**Security**

1. **Cap the `/EmbeddedFiles` name tree on write**: `MutableDocument::attach_file`
   caps depth at 64 but not entry count; refuse once the tree reaches 4096
   entries and add a bounded-time test.
2. **Cap the renderer's graphics-state and optional-content stacks**: reject
   content that pushes more than 256 saved states or nested `BDC`/`BMC`
   sequences instead of allocating per token; add a stack-exhaustion fixture.
3. **Cap form field inheritance depth and sibling count on the write path**:
   reuse the read-side 4096-entry / depth pattern where `set_text` and flag
   setters traverse `/Parent` and `/Kids`; add a bounded-time test.

## Bundle B — `1.39.0` (Features)

**Editing surface completion** — expose the remaining write paths and small
document-model setters, one per PR, with `check-editing.mjs` coverage and
generated TypeScript declarations:

1. `attachFile(name, data, description?)` over `MutableDocument::attach_file`.
2. `setInfoFields(info)` bulk trailer `/Info` update over the existing
   validated setter.
3. `insertPage(index, content?)` at an arbitrary position in the page tree.
4. `movePage(from, to)` for reordering pages.
5. `setPageUserUnit(index, unit)` for page-level `/UserUnit`.
6. `setDocumentLanguage(lang)` writing catalog `/Lang`.
7. `setFormNeedAppearances(on)` writing `/AcroForm /NeedAppearances`.

**Inspection parity with the CLI** — wasm bindings over existing read paths:

8. `streamData(object)` for decoded stream bytes.
9. `formField(name)` for one named field.
10. `pageAt(x, y)` for the page containing a point.
11. `xrefSummary()` for free/in-use/compressed counts.
12. `limits()` for active decoded/object/page limits and repair state.

Skip any feature that cannot land green before 11:15 CET; the bundle needs at
least 10 green feature PRs, and wasm-touching PRs update the size budgets only
with measured npm and demo figures recorded in `docs/PERFORMANCE.md`.

## Slot 3 — `1.39.1` (Maintenance, conditional)

Only if at least 3 green correctness, 3 green performance and 3 green security
PRs from the next queue are merged before 13:00 CET: the remaining maintenance
items from Bundle A that missed the first cut, plus the next borrow/no-clone
performance targets (`viewerPreferences`, `pagePieceInfo`, structure-tree
reads) and the next stack/entry caps (inline parsing, remaining name trees).
Otherwise skip the slot and carry the work to the next window.

## Close — 14:00 CET

Verify clean `main`, green CI, all four crates and npm at the final version,
five GitHub releases per cut, docs.rs, and the Pages `build.json` version and
revision; stop on the local clock.
