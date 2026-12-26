# Release 1.82 window

The group publishes one version across all five artefacts. The feature window
follows `RELEASE-STRATEGY.md`: 10–15 substantial features, one feature per PR,
and no more than two measured performance PRs. A release smaller than ten
features waits; it is not tagged early to fill quota.

## Feature bundle

| # | Feature | State |
| --- | --- | --- |
| 1 | Borrowed page-slice iteration (`Document::with_pages`) | merged #1599; the release's single measured performance PR |
| 2 | Common EUC predefined CMap rendering | merged #1602 |
| 3 | Rendering mappings for all 47 predefined CMaps | merged #1603 |
| 4 | XMP well-formedness and PDF/A extension schemas | merged #1606; post-merge audit fixes required before release |
| 5 | Linearised `DocumentBuilder` output with both hint tables | audit corrections in flight; PR #1607 unmerged |
| 6 | XMP property membership and value types | candidate |
| 7 | Conditional linearised hint tables for outlines, threads, named destinations and forms | candidate; follows the builder writer |
| 8 | Opt-in bundled CMYK profile with DCT plumbing and oracle measurement | implemented; feature-enabled expectations and full gate in flight |
| 9 | Opt-in Catmull-Rom bicubic magnification with quality and performance measurements | audit corrections in flight; additive non-breaking API required |
| 10 | Linearised rewriting of opened documents | candidate; follows the builder writer |

Documentation and release-tooling PRs, including #1604, do not count as
features. Candidates are promoted only with a concrete failing case or user-
visible capability and focused proof; they are not split into method-sized
PRs to reach the count.

## Exit gate

Before tagging 1.82.0:

- at least ten features from the table are merged with green PR and main CI;
- `cargo gate --full` is green on the integrated tree;
- npm, demo, browser and WASI sizes have actual measurements and headroom;
- the changelog contains the feature bundle and no more than two measured
  performance entries;
- crates.io quota is available for all four crates.

## Reserved maintenance window

1.82.1 is a dedicated maintenance-only patch release. It carries no `Added`
entries and bundles 3–6 correctness, 3–6 performance and 3–6 security fixes,
each with focused proof and measured performance numbers where applicable.
Feature work does not consume this slot. If a category has fewer than three
ready fixes, the maintenance release waits rather than becoming thin.

Correctness candidates already measured include raw `/Info`–XMP whitespace and
`dc:creator` cardinality agreement: the public PDF/A-1b trailer regression moved
from 3 agree / 1 disagree to 4 / 0, and the dedicated §6.7.3 directory remains
17 / 0. This fix stays out of the feature bundle. Its integration is paused until
the shared `xmp_xml` audit fix lands; the duplicate-scanner branch is not approved.
