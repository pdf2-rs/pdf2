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

## Outcome (2026-12-31)

Released **1.92.0** at commit
`78e8d1d82a22dfbd6b5d570ef7fc47d696184343` (prep PR `#1936`). All ten
features merged through `#1923`–`1932` and their ledger rows through `#1935`
(`docs/FEATURES.md` `## Release 1.92`, counts 309 status rows / 278 shipped).

The exact 1.92.0 full gate passed: npm **3,796,350 / 3,932,160** gzip
(135,810 B headroom), demo **3,936,968 / 4,096,000** gzip (159,032 B headroom),
browser smoke **524,969 / 542,720** and WASI smoke **536,546 / 552,960**, with
benchmarks within the 10% tolerance. No wasm budget change was needed for this
window. All five tags point at the release commit; crates.io, npm, GitHub
releases, docs.rs and the Pages build were verified by `scripts/release.sh`.

- **1.92.1 maintenance (2026-12-31)**: twelve wasm/stock performance PRs
  (`#1939`–`#1950`) plus `#1951` moving `join_from_code` out of `walk.rs` to
  keep its frozen line allowance, released at `b3e6a6c2` (prep PR `#1952`).
  The exact 1.92.1 full gate measured npm **3,797,455** B gzip (134,705 B
  headroom), demo **3,940,562** B (155,438 B headroom), browser **524,269** B
  (18,451 B) and WASI **537,488** B (15,472 B); all package/smoke/demo checks
  passed and benchmarks stayed within 10% under the unchanged 1.87 budgets.
