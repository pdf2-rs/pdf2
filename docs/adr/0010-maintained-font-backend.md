# 0010 — Maintained font backend for outlines and Type0 recovery

- **Status:** accepted
- **Date:** 2026-12-25
- **Deciders:** repository owner
- **Supersedes:** [0003 — CFF outlines without a new dependency](0003-cff-without-a-dependency.md)
- **Inputs:** [RUSTSEC-2026-0192](https://rustsec.org/advisories/RUSTSEC-2026-0192), PRs #1587 and #1589, and `docs/PERFORMANCE.md`

## Context

ADR 0003 chose `ttf-parser` because it was already a dependency and read the
synthesised sfnt container used for bare CFF programs. That technical
measurement remains valid: `skrifa` also needs an sfnt container for that
input.

RUSTSEC-2026-0192 subsequently marked `ttf-parser` 0.25.1 unmaintained, with no
safe upgrade. The previous root-only cargo-deny graph did not include the
`pdf2-render` edge, so a green root check did not clear the advisory.

## Decision

1. Use `skrifa` 0.50 and `read-fonts` 0.47, with default features disabled and
   `libm` enabled, for sfnt outlines, Unicode and Macintosh cmaps, glyph names
   and IDs, and conservative Type0 recovery. The dedicated Type 1 PFB reader
   remains in `crates/pdf2-render/src/type1.rs`.
2. Keep ADR 0003's bare-CFF container and CID charset inversion. Private
   compatibility code covers read-fonts' format-2 cmap iteration gap; bare CFF
   and CID-keyed CFF charset inversion are not guessed by Type0 recovery.
3. Add no advisory ignore. CI checks every workspace root with all features,
   and the licence policy records the permissive Unicode-3.0 dependencies and
   the unavoidable syn 2/syn 3 major-version exception explicitly.

## Consequences

- The workspace dependency graph contains no `ttf-parser`; alloc-only
  thumbv7em and wasm builds remain supported.
- Default artifacts carry the measured backend cost rather than hiding it
  behind an opt-in. Browser, WASI, npm and demo measurements and budgets are
  recorded in `docs/PERFORMANCE.md`.
- PR #1577 recorded 420 renderer tests and 14/14 byte-identical saved-pixel
  comparisons. PRs #1587 and #1589 added fresh full gates and green merged-main
  CI on the integrated tree.

## Revisit when

A maintained alternative preserves the same bare-CFF, cmap, glyph-name,
`no_std`, MSRV and licence behavior with less compatibility code, or the
fontations dependency line changes its supported platforms or licences.
