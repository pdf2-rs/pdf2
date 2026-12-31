# Release 1.93 plan — feature window after 1.92.1

Status: queued. Twelve additive, semver-safe features, each in its own PR with
focused tests. New parallel public types and methods only: no new fields on
existing public structs, no new variants on exhaustive public enums, `no_std` +
`alloc`, no new dependencies, documented public items, and <=500-line modules.

Excluded from this window: areas already decided in `docs/FEATURES.md` and
`docs/DEFERRED.md` (JavaScript actions/scripting, `/Extensions`, `/SpiderInfo`,
page `/ID`/`/IDS`/`/URLS`, web capture, 3D, XFA, signatures, tagged PDF).

## Feature queue — twelve capabilities

| # | Feature | Spec entry | Shape |
|---|---|---|---|
| 1 | ExtGState black-generation and undercolour-removal functions | §8.4.5 Table 57 | `/BG`, `/BG2`, `/UCR`, `/UCR2` read + authoring |
| 2 | ExtGState line state | §8.4.5 Table 57 | `/LW`, `/LC`, `/LJ`, `/ML`, `/D` read + authoring |
| 3 | ExtGState flatness tolerance | §8.4.5 Table 57 | `/FL` read + authoring |
| 4 | ExtGState constant alpha | §8.4.5 Table 57 | `/CA` and `/ca` read + authoring |
| 5 | ExtGState blend mode | §8.4.5 Table 57 | `/BM` name/array read + authoring |
| 6 | ExtGState font entry | §8.4.5 Table 57 | `/Font [font size]` read + authoring |
| 7 | ExtGState soft mask | §8.4.5 Table 57 | `/SMask` `None` or mask dictionary read + authoring |
| 8 | Page default colour-space resources | §8.6.5.6 Table 74 | `/Resources /ColorSpace` `/DefaultGray`, `/DefaultRGB`, `/DefaultCMYK` read + authoring |
| 9 | Screen annotation action dictionary | §12.5.6.18 Table 190 | `/A` action read + authoring on `/Screen` annotations |
| 10 | Image XObject rendering intent | §8.9.5 Table 87 | `/Intent` read + authoring in page image XObjects |
| 11 | Form XObject reference dictionary | §8.10.4 Table 97 | `/Ref` (`/F`, `/Page`, `/ID`) read + authoring |
| 12 | External stream file keys | §7.3.8.1 Table 5 | `/F`, `/FFilter`, `/FDecodeParms`, `/DL` read + validation/authoring |

Each feature PR lands its implementation and focused tests only; the shared
ledger rows (`docs/FEATURES.md` and `docs/OBJECTIVES.md`) and the 1.93.0 release
record land in follow-up docs PRs.

## Outcome (2026-12-31)

Released **1.93.0** at commit
`1e33d55220d6be8ae6a7c8246dd8dd0d94b79c12` (prep PR `#1968`). All twelve
features merged through `#1955`–`#1966` and their ledger rows through `#1967`
(`docs/FEATURES.md` `## Release 1.93`, counts 321 status rows / 290 shipped).

The exact 1.93.0 full gate passed: npm **3,803,107 / 3,932,160** gzip
(129,053 B headroom), demo **3,942,760 / 4,096,000** gzip (153,240 B headroom),
browser smoke **524,301 / 542,720** and WASI smoke **537,403 / 552,960**, with
benchmarks within the 10% tolerance. No wasm budget change was needed for this
window. All five tags point at the release commit; crates.io, npm, GitHub
releases, docs.rs and the Pages build were verified by `scripts/release.sh`.
