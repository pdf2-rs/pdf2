# Release 1.88 plan — feature window after 1.87.1

Starting point: `main` at `6e20da60` (1.87.1 docs record). This window is
**features**: twenty additive, semver-safe capabilities, one per PR, followed by
the `1.88.0` gate, release PR and five-artefact verification through
`scripts/release.sh`.

Constraints unchanged: every public item documented; no new variants on
exhaustive public enums and no new fields on existing public structs; parallel
models/methods for additions; `no_std`/`alloc`; MSRV 1.100; bounded readers with
finite/entry/depth caps; one focused test per capability; one `docs/FEATURES.md`
row and synced gated `docs/OBJECTIVES.md` counts (ledger rows land together
after the feature PRs); file-length budgets (`xtask lines`, `document_edit.rs`
module declarations compacted in this plan PR to leave room for new edit
modules).

## Feature queue — twenty capabilities

| # | Feature | Spec |
| --- | --- | --- |
| 1 | Stamp annotation `/Name` and `/IT` read model/authoring | §12.5.6.12 |
| 2 | Common annotation `/Lang` read/authoring | §12.5.2 Table 166 |
| 3 | Common annotation `/ExData` external-data dictionary read/authoring | §12.5.2 Table 166 |
| 4 | PDF 2.0 annotation `/Path` geometry for Ink, Polygon and PolyLine | §12.5.6.9, §12.5.6.13 |
| 5 | Widget `/MK` caption position, icon fit and caption/icon entries | §12.5.6.19 Table 192 |
| 6 | Link `/PA` original URI action read/authoring | §12.5.6.5 Table 176 |
| 7 | Redact `/RO` replacement appearance form reference | §12.5.6.23 Table 195 |
| 8 | Screen annotation model and authoring | §12.5.6.17 Table 190 |
| 9 | Line and Polygon/PolyLine `/IT` intents | §12.5.6.7, §12.5.6.9 |
| 10 | Annotation `/StructParent` read/authoring | §12.5.2 Table 166 |
| 11 | Popup annotation `/Open` read/authoring | §12.5.6.15 Table 188 |
| 12 | Page `/StructParents` read/authoring | §7.7.3.4 Table 32 |
| 13 | Page `/OutputIntents` PDF 2.0 override read/authoring | §14.11.2 Table 31 |
| 14 | Optional-content membership `/OCMD` read/authoring | §8.11.2.2 Table 99 |
| 15 | Portfolio collection item `/CI` values read/authoring | §7.11.4.1 Table 43 |
| 16 | Catalog `/NeedsRendering` read/authoring | §7.7.2 Table 29 |
| 17 | `/Sound` action read/authoring | §12.6.4.14 Table 212 |
| 18 | `/Movie` action read/authoring | §12.6.4.15 Table 213 |
| 19 | `/Rendition` action read/authoring | §12.6.4.13 Table 211 |
| 20 | `/GoTo3DView` action read/authoring | §12.6.4.16 Table 214 |

Each PR lands its implementation and focused tests only; the shared ledger rows
(`docs/FEATURES.md` and `docs/OBJECTIVES.md`) and the 1.88.0 release record land
in follow-up docs PRs.
