# Release 1.82 window

The group publishes one version across all five artefacts. The feature window
follows `RELEASE-STRATEGY.md`: 10–15 substantial features, one feature per PR,
and no more than two measured performance PRs. A release smaller than ten
features waits; it is not tagged early to fill quota.

**Status at 2026-12-26 20:15 CET:** **thirteen features are merged**, each with
green PR and post-merge `main` CI. The integrated final commit is
`c4066e41` (`feat(render): support Windows symbolic simple TrueType cmaps
(#1617)`). `cargo gate --full` passed on an exact fresh copy of that tree: all
gate steps, no_std x86_64 and thumbv7em targets, Clippy, wasm browser and WASI
smoke checks, browser demo interactions, the wasm package checks and 42 gated
benchmark metrics within 10% tolerance after one retry. The release remains
**untagged**: crates.io quota for all four crates has not been verified in this
window, and independent review nodes were unavailable so maintainer
self-review took over for the final three PRs (#1615, #1616, #1617).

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

Bicubic Catmull-Rom magnification is **excluded** (measured magnified slowdowns
and ringing lack an approved tradeoff), and arbitrary opened-document
linearised rewriting remains **blocked** pending a rewrite design and proof.
Documentation and release-tooling PRs, including #1604 and the final status PR,
do not count as features.

## Exit gate

- [x] At least ten features merged with green PR and post-merge main CI:
      **thirteen** merged, latest post-merge main CI green at `c4066e41`.
- [x] `cargo gate --full` green on the integrated tree: passed on an exact fresh
      source copy of `c4066e41`; 42 gated benchmark metrics within tolerance.
- [x] Actual wasm artifact measurements and headroom: final CI runner on
      `#1617` measured npm **3,522,415 / 3,530,752 gzip** (8,337 bytes
      headroom) and demo **3,667,072 / 3,676,160 gzip** (9,088 bytes
      headroom), with package checks and all browser demo interactions passed;
      `gate --full` passed the WASI and browser smoke size checks.
- [x] Changelog contains the feature bundle and no more than two measured
      performance entries; the measured performance entry is the borrowed
      page-slice iteration (#1599).
- [ ] Confirm crates.io quota for all four crates before pushing any
      `pdf2-v1.82.0`/`render-v1.82.0`/`cli-v1.82.0`/`wasm-v1.82.0`/`npm-v1.82.0`
      tags. Do not tag until this is checked on the owner account.

## Reserved maintenance window

1.82.1 is a dedicated maintenance-only patch release. It carries no `Added`
entries and bundles 3–6 correctness, 3–6 performance and 3–6 security fixes,
each with focused proof and measured performance numbers where applicable.
Feature work does not consume this slot. If a category has fewer than three
ready fixes, the maintenance release waits rather than becoming thin.

Correctness candidates already measured include raw `/Info`–XMP whitespace and
`dc:creator` cardinality agreement: the public PDF/A-1b trailer regression moved
from 3 agree / 1 disagree to 4 / 0, and the dedicated §6.7.3 directory remains
17 / 0. This fix landed in the feature bundle (#1613) and does not count as a
1.82.1 slot. The reserved maintenance window remains open and waits for the
required three-fix minimum in each category.
