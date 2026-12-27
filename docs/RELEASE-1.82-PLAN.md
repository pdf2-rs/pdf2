# Release 1.82 window

The group publishes one version across all five artefacts. The feature window
follows `RELEASE-STRATEGY.md`: 10–15 substantial features, one feature per PR,
and no more than two measured performance PRs. A release smaller than ten
features waits; it is not tagged early to fill quota.

**Status at 2026-12-27 02:16 CET:** **fourteen 1.82.0 features and the 1.82.1
maintenance bundle are released**, each with green PR and post-merge `main` CI.
**1.82.0 was released on 2026-12-26 at `1913f543`** by
`scripts/release.sh 1.82.0 --theme features`; **1.82.1 was released on
2026-12-27 at `27ef5965`** (`chore: prepare the 1.82.1 release (#1632)`) by the
maintenance flow and verified from crates.io, npm, all five GitHub releases,
docs.rs, and Pages. The final 1.82.1 `cargo gate --full` passed; the release PR
and post-merge `main` CI were green. Independent review nodes were unavailable,
so maintainer self-review covered the final feature PRs (#1615, #1616, #1617,
#1620) and the nine maintenance fixes.

## Feature bundle

| # | Feature | State |
| --- | --- | --- |
| 1 | Borrowed page-slice iteration (`Document::with_pages`) | merged #1599; the release's single measured performance PR |
| 2 | Common EUC predefined CMap rendering | merged #1602 |
| 3 | Rendering mappings for all 47 predefined CMaps | merged #1603 |
| 4 | XMP well-formedness and PDF/A extension schemas | merged #1606; audit follow-up merged #1611 |
| 5 | Linearised `DocumentBuilder` output with both hint tables | merged #1607 |
| 6 | Vertical predefined CMap composition over the Adobe maps | merged #1610 |
| 7 | XMP property membership/value types and strict shared XML model | merged #1611 |
| 8 | Shared Info/XMP property comparison for veraPDF agreement | merged #1613 |
| 9 | Opt-in bundled CMYK profile with DCT plumbing and oracle measurement | merged #1612; opt-in feature only, oracle mean still above target and render cost disclosed |
| 10 | Pattern-painted outline text in fill, stroke and fill+stroke modes | merged #1614 |
| 11 | Reader-side appearance synthesis for appearance-less annotations | merged #1615 |
| 12 | Type 3 text rendering modes 3–7 per ISO 32000-2 §9.3.6 | merged #1616 |
| 13 | Windows symbolic `(3,0)` simple TrueType cmap support | merged #1617 |
| 14 | Opt-in Catmull-Rom image magnification with bounded ringing and measured tradeoffs | merged #1620 |

Arbitrary opened-document linearised rewriting remains **blocked** pending a
rewrite design and proof. Documentation and release-tooling PRs, including
#1604, #1618, #1619 and the final status PR, do not count as features.

## Exit gate

- [x] At least ten features merged with green PR and post-merge main CI:
      **fourteen** merged, latest post-merge main CI green at `00a3337e`.
- [x] `cargo gate --full` green on an integrated feature tree: passed on an
      exact fresh source copy of `c4066e41`; the final bicubic PR `#1620`
      carried all Gate/Benchmark/no_std/wasm/oracle checks, and its post-merge
      `main` CI is green.
- [x] Actual wasm artifact measurements and headroom: final CI runner on
      `#1620` measured npm **3,529,185 / 3,530,752 gzip** (1,567 bytes
      headroom) and demo **3,671,855 / 3,676,160 gzip** (4,305 bytes
      headroom), with package checks and all browser demo interactions passed.
- [x] Changelog contains the feature bundle and the measured performance
      entries (borrowed page slices plus the dispatched opt-in feature cost
      notes); the measured generic performance PR is #1599.
- [x] Run the 1.82.0 release/tag sequence after the final gate: released and
      verified from `1913f543` on 2026-12-26; all five artifacts and registries
      report 1.82.0.

## Reserved maintenance window

1.82.1 is a dedicated maintenance-only patch release. It carries no `Added`
entries and bundles 3–6 correctness, 3–6 performance and 3–6 security fixes,
each with focused proof and measured performance numbers where applicable.
Feature work does not consume this slot. If a category has fewer than three
ready fixes, the maintenance release waits rather than becoming thin.

**1.82.1 shipped 2026-12-27 at `27ef5965`** with the full minimum bundle, one
fix per PR, and no `Added` entries:

- **Correctness (3)**: vertical traced glyph advances follow the text-matrix
  column (#1623); indirect rectangle/BBox entries resolve (#1624); `Tr` modes
  5/6 paint before adding the glyph clip (#1625).
- **Performance (3)**: offscreen groups composite only dirty rows (#1629,
  measured **6.295708 → 1.559730 ms/render** on a 3000×3000 annotation probe,
  output hash unchanged); short text-extraction operands stay inline (#1630,
  `pages-1000` allocations **29,976 → 28,976**, bytes **4,900,959 → 4,516,959**);
  colour operators avoid per-operator allocations (#1631, probe **6.489308 →
  5.458883 ms/render**, allocations **100,068 → 50,067**, output hash unchanged).
- **Security (3)**: aggregate article-thread beads are capped at 4096 (#1626);
  squiggly segment counts clamp before the `usize` cast (#1627); mesh
  `/BitsPerFlag` is bounded to 1–32 (#1628).

The maintenance release maintains the rule: the next maintenance window waits
for three ready fixes in each category rather than cutting a thin release.
