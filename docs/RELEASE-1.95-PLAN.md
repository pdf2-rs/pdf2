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
