# Release 1.90 plan — feature window after 1.89.1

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
| 1 | Signature/form field `/Lock` dictionary | §12.7.3 Table 220, lock dictionary Table 233 | `FormFieldLock` read + `set`/`clear` on the field |
| 2 | Form field `/SV` seed-value dictionary | §12.7.3 Table 220, Table 234 | `FormFieldSeedValues` read + `set`/`clear` |
| 3 | Launch action `/Win` platform dictionary | §12.6.4.6 Table 207 | `LaunchPlatformDetail` for `/Win` (file/parameters/default dir) read + authoring |
| 4 | Catalog `/Names /Templates` name tree | §7.7.4 Table 35 | `template_name_tree` read + set/clear |
| 5 | Page `/TemplateInstantiated` | §7.7.3.3 Table 30 | per-page boolean read + set/clear |
| 6 | Catalog `/Names /Renditions` name tree | §7.7.4 Table 35, §13.7 | rendition-name map read + set/clear |
| 7 | Catalog `/Names /AlternatePresentations` name tree | §7.7.4 Table 35, §13.5 | alternate-presentation name map read + set/clear |
| 8 | Optional-content configuration `/Creator` | §8.11.4.3 Table 100 | default/named config creator text read + set/clear |
| 9 | Optional-content membership `/VE` visibility expression | §8.11.2.2 Table 99 | parallel `VisibilityExpression` read + authoring |
| 10 | Sound annotation model and authoring | §12.5.6.16 Table 189 | `/Subtype /Sound`, `/Sound`, `/Name` read + add |
| 11 | TrapNet annotation model and authoring | §12.5.6.21 Table 194 | `/Subtype /TrapNet`, `/TrapNet` read + add |
| 12 | ExtGState `/UseBlackPtComp` | §8.4.5 Table 58 | page graphics-state read + authoring preserving other entries |

Each feature PR lands its implementation and focused tests only; the shared
ledger rows (`docs/FEATURES.md` and `docs/OBJECTIVES.md`) and the 1.90.0 release
record land in follow-up docs PRs.
