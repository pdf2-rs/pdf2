# Release 1.85 plan — feature window after 1.84.1

Starting point: `main` at `e5e02d88` (`docs: record the 1.84.1 maintenance release`),
version `1.84.1`. The maintenance rotation (correctness → clean code →
performance, plus the security batch) is complete and released; this window is
**features**: additive capabilities, one per PR, no mixed themes, up to two
measured performance PRs, one clean-code consolidation, then the `1.85.0` gate,
release PR and five-artefact verification through `scripts/release.sh`.

Constraints unchanged: every public item documented; semver-safe additive API
(no new variants to exhaustive public enums and no new fields on existing
public structs — use a parallel struct/method); `no_std`/`alloc`; MSRV 1.100;
one fixture or in-test document per capability; CLI and wasm parity where the
existing capability has it; each feature PR adds one `docs/FEATURES.md` status
row and syncs the gated `docs/OBJECTIVES.md` counts block (`cargo run -q -p
xtask -- objective`), and stays within file-length allowances (`xtask lines`).

## Feature queue — twelve additive candidates

1. **Line annotation geometry and caption properties** — read `/L`, `/LL`, `/LLE`,
   `/LLO`, `/Cap`, `/CP`, `/CO` and set them through a `LineAnnotationProperties`
   writer; CLI and wasm property extensions. Reuse `annotation_free_text` split,
   `add_line_annotation`, and `tests/annotation_authoring.rs`. §12.5.6.7
   Table 178.
2. **Annotation normal appearance extraction** — `page_annotation_appearance`
   returns the resolved `/AP /N` stream (state via `/AS`, BBox, Matrix, decoded
   bytes) without changing the renderer or flatten paths; CLI
   `annotations --extract-appearance`, wasm accessor. Reuse
   `flatten_normal_appearance`, `stream_data`, `annotation-missing-state.pdf`
   and `annotation-defaults.pdf`. §12.5.5, Table 166.
3. **Annotation `/AF` associated files** — read per-annotation associated files
   and attach/remove files on an annotation, matching page/catalog `/AF`
   patterns; CLI and wasm parity. Reuse `navigate::associated_files`,
   `attach_file_to_page`, `tests/attachment_authoring.rs`. §14.13, Table 166.
4. **Attachment `/Params` checksum and size verification** — verify decoded
   embedded-file bytes against `/Params /Size` and `/CheckSum` MD5, returning
   computed values and match flags; CLI `attachments --verify`, wasm
   `verifyAttachment`. Reuse `attachment_params`, `md5`, existing attachment
   fixtures. §7.11.4.2 Table 44.
5. **Structured XMP fields for page `/Metadata`** — parse page metadata through
   the catalog `XmpMetadata` parser, with CLI and wasm accessors; reuse
   `metadata::parse`, `set_page_metadata`, existing XMP tests. §14.3.2,
   Table 31.
6. **Popup annotation creation** — atomically create `/Subtype /Popup` and wire
   reciprocal `/Popup`/`/Parent` links with `/Open`, with CLI and wasm
   authoring; reuse `annotation_popup` read model and existing popup tests.
   §12.5.6.14, Table 166.
7. **AcroForm settings read** — public reads for `/AcroForm
   /NeedAppearances` and `/SigFlags` with defaults and validation, plus CLI and
   wasm inspection; setters already exist in `document_edit`. §12.7.2
   Table 218.
8. **Annotation `/CreationDate` read and authoring** — read/write creation dates
   beside existing `/M` metadata, using the existing `PdfDate` date-object
   helper; CLI and wasm property parity. §12.5.2 Table 166, §7.9.4.
9. **Redact annotation details read and update** — read `/OverlayText`, `/DA`,
   `/Q`, `/IC`, `/Repeat` and update them after `add_redact_annotation`;
   parallel `RedactAnnotation`/`RedactProperties` structs and CLI/wasm
   authoring. §12.5.6.23 Table 195.
10. **Annotation `/AS` appearance state read and selection** — public read of
    `/AS`, validated selection/clearing against `/AP /N` state dictionaries;
    CLI and wasm property extensions. Reuse `annotation-missing-state.pdf`
    and renderer `/AS` selection tests. §12.5.2 Table 166, §12.5.5.
11. **Page viewports `/VP` read and authoring** — `Viewport` model, page
    viewports read/set/clear and builder parity for `/BBox`, `/Name`,
    `/Measure`, `/GEO`; CLI/wasm parity. Reuse `page_group` page-dictionary
    patterns and `measure`/`geospatial` parsers. §7.7.3.3 Table 31, §12.9
    Table 265.
12. **Catalog `/Perms` permissions dictionary read model** — expose
    `/DocMDP`, `/UR3`, `/UR`, `/CR` with bounded entries and malformed-entry
    refusals; CLI `info --json` and wasm inspection. Reuse raw parsers in
    `validate_pdfa4_perms`/`validate_permissions` and existing PDF/A fixtures.
    §7.7.2 Table 28, §12.8.

Deferred: `/GoToE` and `/GoToDp` remain deferred because adding variants to the
exhaustive public `ActionDetail` enum (or marking it `#[non_exhaustive]`) is a
semver breaking change and needs a planned enum-extension line.

## Performance and clean-code pass

Two measured performance PRs (before/after numbers, allocations where relevant,
same-output proof) and one clean-code consolidation; no mixed themes with the
feature PRs. Each performance claim uses a temporary probe or focused timing
and is recorded in the PR body and `CHANGELOG.md` notes at release.

## Release gate

1. `cargo gate --full` on the exact release tree (fmt, clippy, tests,
   all-features, docs, no_std, wasm modules/package/demo, benchmark budget).
2. Release notes with `### Added` entries only for shipped capabilities plus
   the measured performance section; no unshipped/deferred items in `Added`.
3. `scripts/release.sh 1.85.0 --theme features --notes <file>`; verify four
   crates on crates.io, npm `pdf2-wasm`, five GitHub releases, docs.rs and the
   live Pages `build.json` from the registries, not the logs.
4. Update `docs/RELEASE-1.85-PLAN.md` and `docs/PERFORMANCE.md` in a docs PR
   with measured budgets and outcome.

## Release outcome

`1.85.0` was released from `e80651dd890e693d63f11128f239a7ce21e4693a`
(`chore: prepare the 1.85.0 release (#1709)`) through `scripts/release.sh` after
a green `cargo gate --full`, green release PR, post-merge `main` CI, Pages
deploy and the five tagged publish workflows. The release script verified all
four crates on crates.io, npm `pdf2-wasm`, all five GitHub releases, docs.rs and
the live Pages `build.json`.

Twelve feature PRs shipped: AcroForm settings read (`#1693`), attachment
`/Params` verification (`#1694`), annotation `/CreationDate` (`#1695`), page
`/Metadata` XMP fields (`#1697`), line annotation geometry/captions (`#1698`),
annotation `/AF` associated files (`#1699`), annotation normal appearance
extraction (`#1700`), redact details (`#1701`), popup creation (`#1702`),
annotation `/AS` state (`#1703`), page viewports `/VP` (`#1705`), and catalog
`/Perms` read model (`#1704`). Two measured performance PRs (`#1706` ASCII
search origin allocations, `#1708` borrowed renderer operators) and one
clean-code consolidation (`#1707` page-index lookup/error sharing) landed in
the same window.

The full gate measured npm **3,692,314 B gzip** (ceiling **3,788,800**, 96,486 B
headroom), demo **3,830,266 B gzip** (ceiling **3,942,400**, 112,134 B headroom),
browser smoke **535,972 B gzip** (ceiling **542,720**) and WASI smoke
**546,745 B gzip** (ceiling **552,960**). The feature batch stepped the npm/demo
ceilings from 3610/3750 KiB to **3640/3790 KiB** in `#1698`/`#1700` and then to
**3700/3850 KiB** in `#1703`. Benchmarks passed within the 10% gate
(`pages-1000.pages_s` 666,207; `read_mb_s` 58.3; `text_pages_s` 554,867).

## `1.85.1` maintenance outcome

Eleven maintenance PRs landed after `1.85.0`: correctness `#1711` (flatten `/AS`
misses stay unflattened), `#1713` (exact finite appearance `/Matrix`/`/BBox`),
`#1714` (bounded indirect chains in permissions/metadata) and `#1712` (reject
non-finite annotation geometry/colours/opacity); performance `#1715` (ASCII
search scans originals without lowercase allocations), `#1721` (single-fetch
attachment verification with bounded borrowed stream data) and `#1719`
(BTreeMap popup lookup); security `#1716` (annotation `/AF` name-tree entry
budget and borrowed children), `#1718` (aggregate page-viewport entry cap) and
`#1717` (form `/CO` length checked before copy); clean code `#1720` (shared form
field write-target lookup).

`1.85.1` was released from `9497a8aefc868b66f559b6f0ab99810e7a777550`
(`chore: prepare the 1.85.1 release (#1722)`) through `scripts/release.sh` after
a green `cargo gate --full`, green release PR and post-merge main CI/Pages, and
the five tagged publish workflows. The release script verified four crates on
crates.io, npm `pdf2-wasm`, all five GitHub releases, docs.rs and live Pages
`build.json`. The final gate measured npm **3,697,261 B gzip** (ceiling
**3,788,800**, 91,539 B headroom), demo **3,831,638 B gzip** (ceiling
**3,942,400**, 110,762 B headroom), browser smoke **533,542 B gzip** (ceiling
**542,720**) and WASI smoke **544,168 B gzip** (ceiling **552,960**), with
benchmarks within the 10% gate (`pages-1000.pages_s` 665,111; `read_mb_s` 57.0;
`text_pages_s` 565,163).

## Next cycle

The 1.85 feature window and 1.85.1 maintenance cycle are complete; the 1.86
feature window is planned in `docs/RELEASE-1.86-PLAN.md`.
