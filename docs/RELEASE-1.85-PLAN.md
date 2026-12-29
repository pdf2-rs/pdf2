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
