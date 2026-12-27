# Shift plan — 2026-12-27 09:00–16:00 CET

Window: **7 hours**, stopping on the local clock at **16:00 CET**. Last release:
`1.82.1` (maintenance, 2026-12-27 02:14 CET). The next window opens on
**Features**, cut as `1.83.0` from at least ten substantial feature PRs, then a
dedicated maintenance-only `1.83.1` if a complete 3–6 correctness + 3–6
performance + 3–6 security batch is green with quota headroom before the cutoff.

| # | Release | Theme | Bundle | Result |
| --- | --- | --- | --- | --- |
| 1 | `1.83.0` | Features | 10–15 feature PRs, one capability each | Released 2026-12-27 from `81e8d49d` with 12 feature PRs |
| 2 | `1.83.1` | Maintenance | 3–6 correctness + 3–6 performance + 3–6 security fixes, one PR each | Released 2026-12-27 from `ab6ab434` with 3 + 3 + 3 fixes |

## `1.83.0` feature queue — all twelve shipped

All twelve candidates were absent on `main` at `d680807c`; each is additive and
has its own PR and focused tests.

1. CLI page-content editing (`#1639`): `replace-page-content`,
   `append-page-content`, `prepend-page-content`, `clear-page-content`.
2. CLI annotation flattening (`#1638`): `flatten-annotations`.
3. CLI multi-range page labels (`#1637`): `set-page-labels --ranges` JSON array.
4. CLI attachment lifecycle (`#1636`): update/remove document and page
   attachments.
5. Annotation colour editing parity (`#1640`): CLI and wasm stroke/interior
   colour editing.
6. `MutableDocument::add_text_page` (`#1642`): Unicode text page on an opened
   document, exposed to CLI and wasm.
7. Render page region (`#1641`): additive renderer entry points and CLI
   `render --region`.
8. Structured page image/font inventory (`#1643`): core readers, CLI reuse and
   wasm `pageImages`/`pageFonts`/`pageInventory`.
9. Form data export/import (`#1645`): JSON round trip and atomic import in
   core, CLI and wasm.
10. `DocumentBuilder` annotation authoring (`#1646`): links and common markup or
    shape annotations for new documents.
11. wasm `PdfBuilder` encryption (`#1644`) over `DocumentBuilder::encrypt`.
12. wasm `PdfBuilder` linearized save (`#1647`) over
    `DocumentBuilder::save_linearized`.

## `1.83.1` maintenance bundle — all nine shipped

One fix per PR; no `Added` entries; no standalone feature rides along.

- Correctness: flattening uses the first recognised `/BM` array blend mode
  (`#1649`), unknown xref-stream entry types resolve to null per Table 18
  (`#1651`), and imported pages materialise effective crop/rotation geometry
  (`#1654`).
- Performance: wasm `spans`/`spanTexts` cache the page spans (`#1650`), renderer
  font resources are borrowed per `Tf` (`#1652`), and text extraction borrows
  direct font dictionaries (`#1653`); measured numbers are in `CHANGELOG.md`.
- Security: aggregate text-extraction growth is capped at 8 MiB per page
  (`#1657`), flattened path points are capped at 262,144 (`#1656`), and
  `/DeviceN` inventory colourants are capped at 32 (`#1655`).

## Release outcome

Both releases publish the five-artefact group (`pdf2`, `pdf2-render`,
`pdf2-cli`, `pdf2-wasm` crate, npm `pdf2-wasm`) at the group version through
`scripts/release.sh`. The full gate passed locally for both; PR and post-merge
CI were green; crates.io, npm, GitHub releases, docs.rs and the live Pages demo
were verified from the registries after publish. The wasm budgets moved to
**3540 KiB npm / 3690 KiB demo** for the 1.83 feature batch, with the measured
history recorded in `docs/PERFORMANCE.md`; the maintenance patch stayed within
those ceilings (3,554,189 npm / 3,690,702 demo gzip on the release host).
