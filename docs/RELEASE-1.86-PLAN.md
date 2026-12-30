# Release 1.86 plan — feature window after 1.85.1

Starting point: `main` at `9497a8ae` (`chore: prepare the 1.85.1 release`),
version `1.85.1`. The 1.85.0 feature batch and 1.85.1 maintenance cycle are
released; this window is **features**: additive, semver-safe capabilities, one
per PR, plus up to two measured performance PRs, then the `1.86.0` gate, release
PR and five-artefact verification through `scripts/release.sh`.

Constraints unchanged: every public item documented; no new variants to
exhaustive public enums and no new fields on existing public structs (new
parallel structs/methods); `no_std`/`alloc`; MSRV 1.100; bounded readers with
finite/entry/depth caps; one in-test or generated fixture per capability; CLI
and wasm parity where natural; one `docs/FEATURES.md` row and synced gated
`docs/OBJECTIVES.md` counts per feature PR; file-length allowances (`xtask
lines`).

## Feature queue — ten shipped capabilities

1. **Destination view-parameter detail** — read explicit `/XYZ`, `/FitH`,
   `/FitBH`, `/FitV`, `/FitBV`, `/FitR`, `/Fit` arguments and remote
   destination views through `DestinationViewDetail`/`DestinationDetail` and
   `Document::{outline_destinations_detail, link_destinations_detail*,
   named_destination_detail, open_action_destination_detail}`; expose view
   fields in CLI/wasm output without changing existing Rust structs. Reuse
   `navigate::resolve_destination_depth` and `outline_author::DestinationView`
   (which already writes all forms). §12.3.2.2.
2. **Annotation `/AA` additional actions** — read/author annotation additional
   action dictionaries (`/E`, `/X`, `/D`, `/U`, `/Fo`, `/Bl`) with
   `AnnotationAdditionalActions`, `Document::page_annotation_additional_actions`
   and `MutableDocument::{set,clear}_page_annotation_additional_actions`; CLI
   `set-annotation-properties` and wasm parity. Reuse `additional_actions.rs`,
   `action_read.rs`, `action_detail_write.rs`, `update_annotation`. §12.5.3
   Table 166, §12.6.3.
3. **Annotation `/AP /R` rollover and `/AP /D` down appearances** — add
   `AppearanceRole { Normal, Rollover, Down }` and
   `page_annotation_appearance_role`, delegating Normal to the existing API;
   CLI `annotations --extract-appearance --role` and wasm role accessor. Reuse
   state-dictionary/`/AS` resolution. §12.5.5 Table 166.
4. **Action `/Next` chains** — add parallel `ActionStep { action, next }`
   reader/authoring for link/field/outline/open actions with cycle/depth/entry
   caps; CLI/wasm action JSON exposes `next`. Reuse `action_detail_entry`,
   `action_detail_write`, existing outline/builder patterns. §12.6.2.
5. **AcroForm `/DR` default resources** — read `/DR /Font` alias entries and
   colour-space names via `FormDefaultResources`/`FormFontResource`, and
   author/remove default font aliases on `MutableDocument`/`DocumentBuilder`
   while preserving unrelated resources and making `/DA` appearance resolution
   use them; CLI/wasm parity. Reuse `form_create.rs:124-150`,
   `form_appearance.rs:349`, `form_authoring.rs`. §12.7.2 Table 218.
6. **Outline item `/C` title colour** — parallel `StyledOutlineEntry` read model
   and authoring for outline title RGB colour, rounded through existing
   outline/builder APIs; CLI/wasm expose colour. Reuse
   `outline_author.rs:48-98`, `outline_action.rs`. §12.3.3 Table 154.
7. **Info `/Trapped` and custom string entries** — add `InfoExtras`/trapped
   read/write (`True`/`False`/`Unknown`) and custom string entry authoring on
   `MutableDocument`/`DocumentBuilder`, preserving extras when standard Info
   fields are set; CLI `info --json` and wasm expose extras. Reuse
   `info.rs:16-113`, `caps::check_text`, date validation. §14.3.3.
8. **Watermark annotation model and authoring** — read `/Subtype /Watermark`
   with `/FixedPrint` (`/Matrix`, `/H`, `/V`) and `/AP` presence through
   `WatermarkAnnotation`, and author a watermark annotation with generated
   `/AP /N` and `/FixedPrint`; CLI/wasm parity. Reuse
   `stamp_annotation.rs`, `annotation_appearance.rs`, `annotation_style.rs`.
   §12.5.6.22 Tables 190/191.
9. **Page prepress entries `/BoxColorInfo` and `/SeparationInfo`** — read and
   author/clear page box-colour dictionaries (`/MediaBox`/`/CropBox`/`/BleedBox`/
   `/TrimBox`/`/ArtBox`, `/D`) and separation info (`/Pages`,
   `/DeviceColorant`, `/ColorSpace`) on `MutableDocument`/`DocumentBuilder`;
   CLI/wasm page accessors. Reuse page overlay and box validation patterns.
   §14.11.2.2 Table 396, §14.11.4 Table 400.
10. **Complete file-specification details** — parallel `FileSpecDetails` read
    model and authoring for `/FS`, `/F`, `/UF`, `/DOS`, `/Mac`, `/Unix`, `/ID`,
    `/V` and `/RF` related file specs, preserving `/EF`/`/Desc`/relationship;
    CLI `attachments --details` and wasm accessors. Reuse embedded/associated
    file helpers. §7.11.2.2 Table 44.

Optional 11th/12th if the window permits: **Output-intent external profile
reference `/DestOutputProfileRef`** (§14.11.5 Table 402) and **ExtGState
prepress/colour-state detection** (§8.4.5 Table 58; `/OP`, `/op`, `/OPM`,
`/RI`, `/TR`, `/TR2`, `/HT`).

Deferred still: `/GoToE`/`/GoToDp` (needs a planned `ActionDetail`
enum-extension line; parallel extended model can be a later candidate).
Structure-tree reading already ships despite a stale ledger row; authoring
remains ADR non-goal.

## Performance and clean-code

Up to two measured performance PRs (before/after allocations/timing, identical
output) and one behavior-preserving clean-code consolidation if fit inside the
window; no mixed themes with feature PRs.

## Release gate

1. `cargo gate --full` on the exact release tree (fmt, clippy, tests,
   all-features, docs, no_std, wasm modules/package/demo, benchmark budget).
2. Release notes with `### Added` entries for shipped capabilities plus
   measured performance; no unshipped/deferred items in `Added`.
3. `scripts/release.sh 1.86.0 --theme features --notes <file>`; verify four
   crates on crates.io, npm `pdf2-wasm`, five GitHub releases, docs.rs and the
   live Pages `build.json` from the registries, not logs.
4. Update `docs/RELEASE-1.86-PLAN.md` and `docs/PERFORMANCE.md` in a docs PR
   with measured budgets and outcome.

## Outcome (2026-12-29)

Released **1.86.0** at commit
`3b7590f4e1b92a36d51bf25841928e99e5c5288e` (prep PR `#1737`), from ten
feature PRs:

| # | Feature | PR |
| --- | --- | --- |
| 1 | Destination view-parameter detail | `#1728` |
| 2 | Annotation `/AA` additional actions | `#1726` |
| 3 | Annotation `/AP` rollover and down roles | `#1725` |
| 4 | Action `/Next` chains | `#1727` |
| 5 | AcroForm `/DR` default resources | `#1731` |
| 6 | Info `/Trapped` and custom entries | `#1729` |
| 7 | Watermark annotations | `#1732` |
| 8 | Page `/BoxColorInfo` and `/SeparationInfo` | `#1733` |
| 9 | Complete file-specification details | `#1734` |
| 10 | Output-intent `/DestOutputProfileRef` | `#1735` |

Outline item `/C` title colour (`#1730`) was deferred rather than forced: after
`/Next` chains merged, integrating its outline authoring touched ten files and
72 conflict markers; it is a later-window candidate. The optional ExtGState
prepress entry and separate measured performance/clean-code PRs were not
needed to keep the window at ten features. Wasm ceilings stepped to **3840 KiB
npm / 4000 KiB demo** in `#1732` after CI measured 3,812,430 B npm.

The exact 1.86.0 full gate passed: npm **3,763,012 / 3,932,160** gzip, demo
**3,905,539 / 4,096,000** gzip, browser **527,024 / 542,720**, WASI
**537,842 / 552,960**, and benchmarks within the 10% tolerance. A pre-release
file-length gate failure (`src/document_edit.rs` 503 > 500 lines after the
feature merges) was fixed in `#1736` before the release rerun.

## `1.86.1` maintenance outcome

Twelve maintenance PRs landed after `1.86.0`: correctness `#1748` (refuse
non-finite and oversized destination view arguments), `#1749` (precheck Info
extras entry ceiling before building) and `#1750` (roll back output-intent
writes when object numbers run out); performance `#1741` (share parsed
annotation dictionaries and cap subtypes), `#1742` (borrow prepress pages and
cache page ids), `#1743` (borrow cached page content in render/wasm/byte count)
and `#1744` (probe image colour context once per draw); security `#1745` (bound
aggregate action entries across bulk reads), `#1746` (bound aggregate file-spec
ID/text bytes) and `#1747` (bound output-intent profile-ref retention);
`#1751` (borrow AcroForm `/DR` alias chains and detect cycles); clean code
`#1740` (share the 16-hop indirect-reference resolver).

`1.86.1` was released from `df998ec401ee03361bb5ffec5f75892f4793998b`
(`chore: prepare the 1.86.1 release (#1752)`) through `scripts/release.sh`
after a green `cargo gate --full`, green release PR and post-merge main
CI/Pages, and the five tagged publish workflows. The final gate measured npm
**3,787,839 B gzip** (ceiling **3,932,160**, 144,321 B headroom), demo
**3,926,527 B gzip** (ceiling **4,096,000**, 169,473 B headroom), browser smoke
**534,485 B gzip** (ceiling **542,720**) and WASI smoke **545,801 B gzip**
(ceiling **552,960**), with benchmarks within the 10% gate.
