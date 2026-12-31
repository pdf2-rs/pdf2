# Release 1.92 plan — feature window after 1.91.1

Status: queued. Ten additive, semver-safe features, each in its own PR with
focused tests. New parallel public types and methods only: no new fields on
existing public structs, no new variants on exhaustive public enums, `no_std` +
`alloc`, no new dependencies, documented public items, and <=500-line modules.

Excluded from this window: areas already decided in `docs/FEATURES.md` and
`docs/DEFERRED.md` (JavaScript actions/scripting, `/Extensions`, `/SpiderInfo`,
page `/ID`/`/IDS`/`/URLS`, web capture).

## Feature queue — ten capabilities

| # | Feature | Spec entry | Shape |
|---|---|---|---|
| 1 | Sound object full model | §13.3 Table 305 | `/Type /Sound`, `/R`, `/C`, `/B`, `/E`, `/CO`, `/CP` read + authoring |
| 2 | Collection split dictionary | §12.3.5 Table 158 | `/Direction` and `/Position` read + set/clear |
| 3 | ExtGState `/AIS` alpha-is-shape flag | §8.4.5 Table 57 | boolean read + set/clear |
| 4 | ExtGState `/TK` text-knockout flag | §8.4.5 Table 57 | boolean read + set/clear |
| 5 | ExtGState `/SA` and `/SM` | §8.4.5 Table 57 | stroke adjustment bool and smoothness number read + set/clear |
| 6 | ExtGState `/HTO` halftone origin | §8.4.5 Table 57 | two-number array read + set/clear |
| 7 | Common rendition dictionary details | §13.2.3.1 Tables 277–278 | `/N`, `/MH`, `/BE` read + set/clear |
| 8 | Selector rendition `/R` | §13.2.3.3 Table 283 | bounded recursive rendition array read + set/clear |
| 9 | Launch `/Mac` compatibility envelope | §12.6.4.6 Table 207 (deprecated undefined) | presence/opaque value read + authoring |
| 10 | Launch `/Unix` compatibility envelope | §12.6.4.6 Table 207 (deprecated undefined) | presence/opaque value read + authoring |

Each feature PR lands its implementation and focused tests only; the shared
ledger rows (`docs/FEATURES.md` and `docs/OBJECTIVES.md`) and the 1.92.0 release
record land in follow-up docs PRs.
