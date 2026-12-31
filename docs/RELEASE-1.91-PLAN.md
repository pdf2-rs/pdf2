# Release 1.91 plan — feature window after 1.90.1

Status: queued. Twelve additive, semver-safe features, each in its own PR with
focused tests. New parallel public types and methods only: no new fields on
existing public structs, no new variants on exhaustive public enums, `no_std` +
`alloc`, no new dependencies, documented public items, and <=500-line modules.

Excluded from this window: areas already decided in `docs/FEATURES.md` and
`docs/DEFERRED.md` (JavaScript actions/scripting, `/Extensions`, `/SpiderInfo`,
page `/ID`/`/IDS`/`/URLS`, web capture).

## Feature queue — twelve capabilities

| # | Feature | Spec entry | Shape |
|---|---|---|---|
| 1 | Rectilinear measure coordinate arrays and number formats | §12.9.1 Tables 267–268 | parallel rectilinear measure read + authoring for `/X`, `/Y`, `/D`, `/A`, `/T`, `/S`, `/O`, `/CYX` and nested `/NumberFormat` |
| 2 | Movie annotations and movie dictionaries | §12.5.6.17 Table 189; §13.4 Table 306 | `MovieAnnotation` + movie dictionary (`/F`, `/Aspect`, `/Rotate`, `/Poster`) read + add |
| 3 | OCMD membership `/OCGs` and `/P` policy | §8.11.2.2 Table 97 | parallel membership/policy read + set/clear preserving `/VE` |
| 4 | Optional-content configuration `/Intent` | §8.11.4.3 Table 99 | default and named config intent read + set/clear |
| 5 | Point-data `/PtData` dictionary | §12.9.1 Table 272 | parallel viewport point-data model read + set/clear |
| 6 | Annotation `/AA` page-event triggers | §12.6.3 Table 197 | `/PO`, `/PC`, `/PV`, `/PI` read + set/clear |
| 7 | Common annotation `/P` page reference | §12.5.2 Table 166 | page reference read + set/clear with page-target validation |
| 8 | OCG usage `/Zoom` magnification range | §8.11.4.4 Table 100 | `/min`/`/max` read + set/clear |
| 9 | OCG usage `/User` audience | §8.11.4.4 Table 100 | `/Type` + `/Name` read + set/clear |
| 10 | Collection colors dictionary | §12.3.5 Table 157 | RGB colour entries read + set/clear |
| 11 | Slideshow dictionary detail/authoring | §13.5 Table 308 | slideshow resources and `/StartResource` read + set/clear |
| 12 | Movie activation dictionaries | §13.4 Table 307 | `/A` activation entries read + set/clear on movie annotations |

Each feature PR lands its implementation and focused tests only; the shared
ledger rows (`docs/FEATURES.md` and `docs/OBJECTIVES.md`) and the 1.91.0 release
record land in follow-up docs PRs.

## Outcome (2026-12-31)

Released **1.91.0** at commit
`931e529e159bf680679bd10e161e40752561f807` (prep PR `#1906`). All twelve
features merged through `#1891`–`1904` and their ledger rows through `#1905`
(`docs/FEATURES.md` `## Release 1.91`, counts 299 status rows / 268 shipped).

The exact 1.91.0 full gate passed: npm **3,796,863 / 3,932,160** gzip
(135,297 B headroom), demo **3,934,564 / 4,096,000** gzip (161,436 B headroom),
browser smoke **523,607 / 542,720** and WASI smoke **536,564 / 552,960**, with
benchmarks within the 10% tolerance. No wasm budget change was needed for this
window. All five tags point at the release commit; crates.io, npm, GitHub
releases, docs.rs and the Pages build were verified by `scripts/release.sh`.

- **1.91.1 maintenance (2026-12-31)**: fourteen maintenance PRs (`#1907`–`#1921`)
  tighten Movie dictionary setter caps and activation parsing, rectilinear
  measure validation, annotation `/AA` trigger and `/P` null handling, OC usage
  indirect `/Usage`, OCMD canonical ids, bounded direct-array reads and
  collection color parsing, and released at `cb1fcc9f` (prep PR `#1933`). The
  exact 1.91.1 full gate measured
  npm **3,795,503** B gzip, demo **3,938,371** B, browser **524,442** B and WASI
  **536,982** B, all within the unchanged 1.87 budgets; all five artefacts were
  verified.
