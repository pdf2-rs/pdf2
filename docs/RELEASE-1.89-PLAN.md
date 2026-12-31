# Release 1.89 plan — feature window after 1.88.1

Starting point: `main` at `d5326f85` (1.88.1 docs record). This window is
**features**: twelve additive, semver-safe capabilities, one per PR, followed by
the `1.89.0` gate, release PR and five-artefact verification through
`scripts/release.sh`.

Constraints unchanged: every public item documented; no new variants on
exhaustive public enums and no new fields on existing public structs; parallel
models/methods for additions; `no_std`/`alloc`; MSRV 1.100; bounded readers with
finite/entry/depth caps; one focused test per capability; one `docs/FEATURES.md`
row and synced gated `docs/OBJECTIVES.md` counts (ledger rows land together
after the feature PRs); file-length budgets (`xtask lines`).

## Feature queue — twelve capabilities

| # | Feature | Spec |
| --- | --- | --- |
| 1 | Page preferred zoom `/PZ` read/authoring | §7.7.3.3 Table 31, §14.10.6 |
| 2 | Page `/DPart` document-part linkage read/authoring | §7.7.3.3 Table 31, §14.12.3 |
| 3 | Catalog base-URI dictionary `/URI /Base` read/authoring | §7.7.2 Table 29, §12.6.4.8 |
| 4 | Named appearance streams (`/Names /AP`) read/authoring | §7.7.4 Table 32, §12.5.5 |
| 5 | Named visible pages (`/Names /Pages`) read/authoring | §7.7.4 Table 32, §12.7.7 |
| 6 | Transition action `/Trans` read/authoring | §12.6.4.15 Table 219 |
| 7 | URI action `/IsMap` flag read/authoring | §12.6.4.8 Table 210 |
| 8 | Launch action `/NewWindow` flag read/authoring | §12.6.4.6 Table 207 |
| 9 | Thread action `/B` bead selector read/authoring | §12.6.4.7 Table 209 |
| 10 | Submit-form action `/CharSet` read/authoring | §12.7.6.2 (PDF 2.0) |
| 11 | Annotation `/ca` non-stroking opacity read/authoring | §12.5.2 Table 166 (PDF 2.0) |
| 12 | PrinterMark annotation `/MN` read/authoring | §12.5.6.20, §14.11.3 |

Each feature PR lands its implementation and focused tests only; the shared
ledger rows (`docs/FEATURES.md` and `docs/OBJECTIVES.md`) and the 1.89.0 release
record land in follow-up docs PRs.

## Outcome (2026-12-31)

Released **1.89.0** at commit
`ab30472979b21377968d120ea25d4a27a503e48a` (prep PR `#1842`). All twelve
features merged through `#1829`–`1840`, the plan through `#1828`, and their
ledger rows through `#1841` (`docs/FEATURES.md` `## Release 1.89`, counts 275
status rows / 244 shipped).

The exact 1.89.0 full gate passed: npm **3,806,466 / 3,932,160** gzip
(125,694 B headroom), demo **3,944,303 / 4,096,000** gzip (151,697 B headroom),
browser smoke **536,083 / 542,720** and WASI smoke **547,398 / 552,960**, with
benchmarks within the 10% tolerance. No wasm budget change was needed for this
window. All five tags point at the release commit; crates.io, npm, GitHub
releases, docs.rs and the Pages build were verified by `scripts/release.sh`.

- **1.89.1 maintenance (2026-12-31)**: fourteen maintenance PRs (`#1844`–`#1857`)
  bounded Thread action reference chains and SubmitForm aggregate budgets,
  aligned reader/authoring validation and dictionary caps for launch, URI,
  transition, rendition, movie, ExData, Stamp, PrinterMark, widget, named-page
  and DPart structures, and released at `54c84431`
  (prep PR `#1859`). The exact 1.89.1 full gate measured npm **3,805,019** B
  gzip, demo **3,943,556** B, browser **535,407** B and WASI **546,940** B,
  all within the unchanged 1.87 budgets; all five artefacts were verified.
