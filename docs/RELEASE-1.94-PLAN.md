# Release 1.94 plan — feature window after 1.93.1

Status: queued. Twelve additive, semver-safe features, each in its own PR with
focused tests. New parallel public types and methods only: no new fields on
existing public structs, no new variants on exhaustive public enums, `no_std` +
`alloc`, no new dependencies, documented public items, and <=500-line modules.
Four of the features remove duplicated core/wasm traversals; the rest extend
resource and font detail inspection.

Excluded from this window: areas already decided in `docs/FEATURES.md` and
`docs/DEFERRED.md` (JavaScript actions/scripting, `/Extensions`, `/SpiderInfo`,
page `/ID`/`/IDS`/`/URLS`, web capture, 3D, XFA, signatures, tagged PDF).

## Feature queue — twelve capabilities

| # | Feature | Spec entry | Shape |
|---|---|---|---|
| 1 | Page colour-space resource details | §8.6.5.2–8.6.6.5 | parallel detail model for `/CalGray`, `/CalRGB`, `/Lab`, `/ICCBased`, `/Indexed`, `/Separation`, `/DeviceN`, `/Pattern` resources read + set/clear |
| 2 | Shading resource details | §8.7.4.2–8.7.4.5 | bounded detail model for shading types 1–7 (`/ShadingType`, colour space, background, bbox, domain, matrix, coords, function, extend, mesh parameters) read + set/clear |
| 3 | Pattern resource details | §8.7.3–8.7.4.1 | tiling/shading pattern detail model (`/PatternType`, paint/tiling type, bbox, steps, matrix, resources, shading) read + set/clear |
| 4 | Form and PS XObject dictionary details | §8.10.2 Table 95; §8.10.5 | parallel Form XObject details (`/FormType`, `/BBox`, `/Matrix`, `/Group`, `/Ref`, metadata) and PS `/Level1` read + set/clear where applicable |
| 5 | Image object dictionary details | §8.9.5 Tables 87–88 | image `/Decode`, `/ImageMask`, `/Mask`, `/SMask`, `/Matte`, `/Interpolate`, `/Intent` detail read + set/clear |
| 6 | Image alternate images | §8.9.5.4 Table 89 | `/Alternates` entries (`/Image`, `/DefaultForPrinting`, `/OC`) read + set/clear with bounded arrays |
| 7 | Optional content on XObjects | §8.11.3 Tables 87, 95 | page resource XObject `/OC` OCG/OCMD/array read + set/clear, sharing the annotation OC model |
| 8 | Public font `/ToUnicode` mapping | §9.10.3 | bounded public codespace/bfchar/bfrange model for a page font's `/ToUnicode` stream |
| 9 | Single-pass named destinations detail | §12.3.2.4 / §12.6.4.7 | additive `Document` API returning name, destination and view detail in one tree pass; wasm `namedDestinations` uses it instead of per-name re-lookups |
| 10 | Single-pass outline projection | §12.3.3 | additive `Document` API combining outline items, action chains, view detail and styling in one traversal; wasm `outlines` consumes it |
| 11 | Optional content groups with usage | §8.11.4.4 | additive `Document` API returning groups together with `/Usage` detail in one `/OCProperties` parse; wasm `layers` consumes it |
| 12 | Single-pass link details with views | §12.5.6.5 / §12.6.3 | additive one-pass page link helper returning action step, local destination detail and remote view detail; wasm `links` consumes it |

Each feature PR lands its implementation and focused tests only; the shared
ledger rows (`docs/FEATURES.md` and `docs/OBJECTIVES.md`) and the 1.94.0 release
record land in follow-up docs PRs.


## Outcome (2027-01-01)

Released **1.94.0** at commit
`5c41e97544a33fce9bea5d7f6590757495fc360b` (prep PR `#2005`). All twelve
features merged through `#1985`–`#1997` (with `#1991` moving page re-exports to
`src/page_reexports.rs` to preserve lib.rs headroom) and their ledger rows
through `#1998` (`docs/FEATURES.md` `## Release 1.94`, counts 333 status rows /
302 shipped).

The exact 1.94.0 full gate passed: npm **3,808,222 / 3,932,160** gzip
(123,938 B headroom), demo **3,948,192 / 4,096,000** gzip (147,808 B headroom),
browser smoke **525,384 / 542,720** and WASI smoke **536,201 / 552,960**, with
benchmarks within the 10% tolerance. No wasm budget change was needed for this
window. All five tags point at the release commit; crates.io, npm, GitHub
releases, docs.rs and the Pages build were verified by `scripts/release.sh`.

- **1.94.1 maintenance (2027-01-01)**: twelve performance PRs (`#1999`, `#2000`,
  `#2001`, `#2002`, `#2003`, `#2004`, `#2006`, `#2007`, `#2008`, `#2009`,
  `#2010`, `#2011`) released at `218c4d821403788cf4412a485d3895f6a3c6dbff`
  (prep PR `#2013`). The exact 1.94.1 full gate measured npm **3,818,287** B
  gzip (113,873 B headroom), demo **3,960,385** B gzip (135,615 B headroom),
  browser **524,644** B and WASI **536,698** B; all package/smoke/demo checks
  passed and benchmarks stayed within 10% under the unchanged budgets.
