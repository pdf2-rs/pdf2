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

## Outcome (2026-12-30)

Released **1.88.0** at commit
`01ff4b8c679ae7b8ca00f4ad5d7b3c2ae1fec1f6` (prep PR `#1806`). All twenty
features merged through `#1785`–`#1804`; their ledger rows landed together in
`#1805` (`docs/FEATURES.md` `## Release 1.88`, counts 263 status rows / 232
shipped). `#1784` locked this plan and moved `document_edit.rs`'s inline tests to
`src/document_edit/tests.rs`, leaving room for the thirteen new edit modules
under the 500-line cap.

Three feature PRs needed a no_std follow-up before merge: `/Path` replaced
`f64::fract`, while the `/IT` and `/Movie` edit modules needed explicit
`alloc::vec::Vec`/`alloc::string::String` imports on the thumbv7em build.

The exact 1.88.0 full gate passed: npm **3,804,311 / 3,932,160** gzip
(127,849 B headroom), demo **3,943,028 / 4,096,000** gzip (152,972 B headroom),
browser smoke **526,566 / 542,720** and WASI smoke **537,451 / 552,960**, with
benchmarks within the 10% tolerance. No wasm budget change was needed for this
window.

## `1.88.1` maintenance outcome

Eighteen maintenance PRs landed after `1.88.0`: `#1808` (reject empty and
control annotation `/Lang` strings on read), `#1809` (reject control
annotation `/IT` bytes on read), `#1810` (validate stamp `/IT` against the
standard intents), `#1811` (`BTreeSet` ExData duplicate-key validation),
`#1812` (reject empty ExData `/Type` and `/Subtype` names), `#1813` (reject
empty and control `/PA` original URIs), `#1814` (reject empty OC usage event
and category names), `#1815` (reject NUL in authored OC usage names),
`#1816`–`#1821` (cap Sound action and stream, Movie action and target, and
GoTo3DView action and target dictionaries), `#1822` (resolve Movie `/A` through
the edit overlay), `#1823` (cap Rendition `/AN` annotation dictionaries),
`#1824` (cap `/MK` and `/MK /IF` dictionaries) and `#1825` (parse `/Path`
coordinates without an intermediate vector).

`1.88.1` was released from `27167d3eea2ae9c6a344db47efd503d617c1ce4d`
(`chore: prepare the 1.88.1 release (#1826)`) through `scripts/release.sh`
after a green `cargo gate --full`, green release PR and post-merge main
CI/Pages, and the five tagged publish workflows. The final gate measured npm
**3,800,057 B gzip** (ceiling **3,932,160**, 132,103 B headroom), demo
**3,940,147 B gzip** (ceiling **4,096,000**, 155,853 B headroom), browser smoke
**533,509 B gzip** (ceiling **542,720**) and WASI smoke **545,096 B gzip**
(ceiling **552,960**), with benchmarks within the 10% gate.
