# Release 1.95 plan — feature window after 1.94.1

Status: queued. Twelve additive, semver-safe features, each in its own PR with
focused tests. New parallel public types and methods only: no new fields on
existing public structs, no new variants on exhaustive public enums, `no_std` +
`alloc`, no new dependencies, documented public items, and <=500-line modules.
The queue continues font/resource detail inspection and adds early-exit
existence checks plus a combined wasm canvas/glyph render path.

Excluded from this window: areas already decided in `docs/FEATURES.md` and
`docs/DEFERRED.md` (JavaScript actions/scripting, `/Extensions`, `/SpiderInfo`,
page `/ID`/`/IDS`/`/URLS`, web capture, 3D, XFA, signatures, tagged PDF).

## Feature queue — twelve capabilities

| # | Feature | Spec entry | Shape |
|---|---|---|---|
| 1 | Font descriptor details | §9.8.1 Table 122 | bounded `FontDescriptorDetail` read via page font inventory APIs (name, family, stretch, weight, flags, bbox, metrics, style/Panose, font file refs) |
| 2 | CID font descendant details | §9.7.3–9.7.5 | parallel `CidFontDetail` read for CIDFontType0/2, CIDSystemInfo, descriptor, DW/W/DW2/W2, CIDToGIDMap |
| 3 | Type 3 font details | §9.6.5 | parallel `Type3FontDetail` read for FontMatrix/FontBBox, CharProcs, Resources, Encoding, FirstChar/LastChar, Widths, ToUnicode |
| 4 | Font encoding dictionary details | §9.6.6 | parallel `FontEncodingDetail` read for base encoding, Differences, embedded CMap stream/CIDSystemInfo/WMode/UseCMap |
| 5 | Form `/DR` non-font resource aliases | §12.7.2 Table 218 | `FormDefaultResourceDetail` reads `/DR` ExtGState, Pattern, Shading, XObject and Properties aliases beyond fonts/colour spaces |
| 6 | OPI dictionaries | §14.11.6.2–14.11.6.3 | bounded `OpiDetail` read for image/form `/OPI` entries (`/1.3`, `/2.0`, file spec, MainImage, Proxy fields) |
| 7 | Function dictionary details | §7.10 | parallel `FunctionDetail` read for sampled/exponential/stitching/PostScript function dictionaries with domain/range/size/encode/decode/bounds/functions |
| 8 | Outline existence check | §12.3.3 | additive `Document::has_outlines()` early-exit check; wasm `hasOutlines` uses it |
| 9 | Link existence check | §12.5.6.5 | additive `Document::has_links()` early-exit check across page annotations; wasm `hasLinks` uses it |
| 10 | Form field existence check | §12.7 | additive `Document::has_form_fields()` early-exit check; wasm `hasForms` uses it |
| 11 | Attachment existence check | §7.11.4 | additive `Document::has_attachments()` early-exit check; wasm `hasAttachments` uses it |
| 12 | Combined wasm canvas and glyph render | §12.3.3 trace path | additive wasm export rendering a page to canvas while returning the traced glyph arrays and report from one paint, avoiding the second traced render |

Each feature PR lands its implementation and focused tests only; the shared
ledger rows (`docs/FEATURES.md` and `docs/OBJECTIVES.md`) and the 1.95.0 release
record land in follow-up docs PRs.

## Outcome (2027-01-01)

Released **1.95.0** at commit `6c74cf26088fc97063d195d6005c9c129b2ba4d4`
(prep PR `#2026`). Ten features shipped through `#2014`, `#2015`, `#2016`,
`#2017`, `#2019`, `#2020`, `#2021`, `#2022`, `#2023` and `#2024`; their ledger
rows landed through `#2025` (`docs/FEATURES.md` `## Release 1.95`, counts 343
status rows / 312 shipped). The OPI dictionary details and page function
dictionary details queue items were deferred to a later window.

The exact 1.95.0 full gate passed locally: npm **3,823,200 / 3,932,160** gzip
(108,960 B headroom), demo **3,963,146 / 4,096,000** gzip (132,854 B headroom),
browser smoke **524,489 / 542,720** and WASI smoke **535,347 / 552,960**, with
benchmarks within the 10% tolerance; no wasm budget change was needed. The
GitHub Gate job failed three times on runner infrastructure (runner disk full,
then `ld terminated with signal 7 [Bus error]`), so the release PR was merged
with an admin bypass after an incident note; all other required checks passed
on the PR.

## 1.95.3 security outcome (2027-01-02)

Released **1.95.3** at commit `bfe12e63798458391272e3b45c12b9d4344874ed`
(prep PR `#2048`). Five security PRs shipped: streaming downscale `u64`
accumulators (`#2043`), a render fuzz target (`#2044`), linear-time decrypted
dictionaries (`#2045`), wasm `report_json` control-character escaping (`#2046`),
and CLI terminal escape neutralization (`#2047`). The first release attempt
failed on a benchmark noise regression (`objects-65000.text_pages_s` 858.0 ->
706.4); a rerun measured 833.3 (-2.9%, within tolerance) and the release
passed. The exact 1.95.3 full gate passed locally: npm **3,850,253 / 3,932,160**
gzip, demo **3,990,821 / 4,096,000** gzip, browser smoke **525,162 / 542,720**
and WASI smoke **535,326 / 552,960**, with benchmarks within the 10% tolerance.
The five tags point at `bfe12e63798458391272e3b45c12b9d4344874ed`; crates.io
reports all four crates **1.95.3**, npm `pdf2-wasm` **1.95.3**, all five GitHub
releases exist with `pdf2-v1.95.3` Latest, docs.rs HTTP **200**, and the live
Pages `build.json` reports **1.95.3** at `bfe12e637984`. Main CI on the release
commit passed.

## 1.95.2 correctness outcome (2027-01-01)

Released **1.95.2** at commit `c02b2d459d24ac942311798437e5799527a63b65`
(prep PR `#2041`). Three correctness-coverage PRs shipped: two-colourant
`/DeviceN` tint and zero-colourant refusal (`#2038`), simple-font
`/MissingWidth` pen advance (`#2039`), and 1/2/4-bit bicubic interpolation
(`#2040`). The window also landed the split Gate CI (`#2037`): the single
`Gate (fmt, clippy, test, docs)` job became `Gate (fmt, lines, ledger,
versions)`, `Clippy (workspace)`, `Test (workspace)`, `Test every feature` and
`Docs`, each on a fresh runner with a distinct cache key and
`CARGO_PROFILE_DEV_DEBUG=0` / `CARGO_PROFILE_TEST_DEBUG=0`; the ruleset's
required status checks were updated to the 15 new contexts.

The exact 1.95.2 full gate passed locally after freeing a full local disk
(`ld: write() failed, errno=28` during the first attempt). The five tags point
at `c02b2d459d24ac942311798437e5799527a63b65`; crates.io reports all four
crates **1.95.2**, npm `pdf2-wasm` **1.95.2**, all five GitHub releases exist
with `pdf2-v1.95.2` Latest, docs.rs HTTP **200**, and the live Pages
`build.json` reports **1.95.2** at `c02b2d459d24`. Main CI on the release commit
passed.

## 1.95.1 performance outcome (2027-01-01)

Released **1.95.1** at commit `e8c2bb7489407aadb341d14f3a1336acd4b224eb`
(prep PR `#2035`). Four measured performance PRs shipped: mesh-shading geometry
cache (`#2029`), inline-image decode cache (`#2030`), text-extraction buffer
reuse and page-content borrow (`#2031`), and wasm accessor caches (`#2032`).
The inline-image fixture grew two legacy files past their frozen line
allowances; `#2033` combines the cache imports and moves the inline fixture
generator into `tests/fixtures/inline_image_fixture.py`. `#2034` re-records the
macos-aarch64 benchmark baseline because the new fixture is legitimately part
of the committed fixtures group.

The exact 1.95.1 full gate passed locally: npm **3,849,920 / 3,932,160** gzip
(82,240 B headroom), demo **3,990,858 / 4,096,000** gzip (105,142 B headroom),
browser smoke **525,061 / 542,720** and WASI smoke **534,432 / 552,960**, with
benchmarks within the 10% tolerance after the baseline re-record. GitHub-hosted
runners continued to fail with disk-full and `ld terminated with signal 7 [Bus
error]`; the line-cap, baseline and release PRs were merged with admin bypasses
after incident notes, and the five tags were pushed manually from the verified
release commit. Main CI on the release commit was still rerunning at record
time.
