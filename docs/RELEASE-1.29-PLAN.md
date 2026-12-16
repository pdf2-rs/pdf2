# Release window 1.29 — through the local 00:00 cutoff (2026-12-16 18:15 → 2026-12-17 00:00 CET)

Rules: at most **three releases**, with at least one **maintenance-only** release;
feature releases bundle **10–15 features**, maintenance releases bundle
**3–6 correctness, 3–6 performance and 3–6 security fixes**; every feature and
fix is its own PR; `cargo gate --full` and CI must be green before merge;
crates.io quota preflight (fewer than 20 versions per crate in the last
24 hours) before each cut; stop on the local clock at 00:00 CET regardless of
branch state.

Maintenance releases are **patch** releases on the current minor line
(`1.29.1`, never a new minor such as `1.30.0`); feature releases are minor
bumps (`1.29.0`, `1.30.0`). `scripts/release.sh` rejects a maintenance release
that does not bump only the patch component.

| Slot | Release | Theme | Cutoff | Bundle |
|---|---|---|---|---|
| 1 | `1.29.0` | Features | 21:30 CET | 14 features: CLI requirements, extensions, structure, document-id, permissions, linearization, page-units; wasm requirements, extensions, isTagged, structureTree, openAction, pageUserUnit, pagePieceInfo |
| 2 | `1.29.1` | Maintenance (patch) | 23:15 CET | 4 correctness, 4 performance, 4 security fixes, no features |
| 3 | `1.30.0` | Features | 23:45 CET | only if at least ten green feature PRs are ready; otherwise skip |

A slot with fewer than the required PRs moves its work to the next window; no
thin feature release and no feature entries in the maintenance release. The
maintenance slot is reserved in parallel and never consumed by the feature
bundle.

## Bundle A — `1.29.0` (Features)

1. **CLI `pdf2 requirements`** — list the catalog `/Requirements` entries
   (requirement type, subtype, version, info) in text and `--json`, reusing
   `Document::requirements`.
2. **CLI `pdf2 extensions`** — list the catalog `/Extensions` developer
   entries (developer prefix, `/BaseVersion`, `/ExtensionLevel`) in text and
   `--json`, reusing `Document::extensions`.
3. **CLI `pdf2 structure`** — report whether `/MarkInfo /Marked` is set and
   print the `/StructTreeRoot` tree (element kinds, `/ActualText`, `/Alt`,
   `/Lang`, content and marked-content children) in text and `--json`,
   reusing `Document::is_tagged` and `Document::structure_tree`.
4. **CLI `pdf2 document-id`** — print the trailer `/ID` pair as permanent and
   changing hex strings in text and `--json`, or report absence, reusing
   `Document::identifier`.
5. **CLI `pdf2 permissions`** — decode the encrypted `/P` bits into
   print, modify, copy, annotate, fill forms, accessibility, assemble and
   high-quality-print booleans in text and `--json`, reporting unencrypted
   documents, reusing `Document::permissions`.
6. **CLI `pdf2 linearization`** — print the first-object `/Linearized`
   dictionary fields (`/L`, `/O`, `/E`, `/N`, `/T`, `/H`) in text and
   `--json`, or report absence, reusing `Document::linearization`.
7. **CLI `pdf2 page-units`** — list each page's effective `/UserUnit` and
   media-box dimensions in text and `--json`, reusing
   `Document::page_user_unit`.
8. **wasm `requirements()`** — return the catalog requirements as an array of
   `{requirementType, subtype, version, info}` objects.
9. **wasm `extensions()`** — return the developer extensions as an array of
   `{developer, baseVersion, extensionLevel}` objects.
10. **wasm `isTagged()`** — return `/MarkInfo /Marked` as a boolean.
11. **wasm `structureTree()`** — return the tagged structure tree as nested
    `{id, kind, actualText, altText, language, children}` objects (children
    discriminated as nested elements, content indexes or marked-content
    names), or `null` when the document is not tagged.
12. **wasm `openAction()`** — return the resolved catalog `/OpenAction` as a
    structured action object (`uri`, `goto` or `other`) or `null`, reusing
    `Document::open_action`.
13. **wasm `pageUserUnit(index)`** — return the page's effective `/UserUnit`
    as a number.
14. **wasm `pagePieceInfo(index)`** — return the page's `/PieceInfo` entries
    as `{application, lastModified, privateType}` objects.

## Bundle B — `1.29.1` (Maintenance patch)

No `Added` entries; four correctness, four performance and four security PRs.

### Correctness

1. **Structure language inheritance** — `Document::structure_tree` must inherit
   `/Lang` from an ancestor when a child structure element has none, matching
   the `StructNode::language` contract; add a nested `Span` test under a
   `/P` carrying `/Lang (en-GB)`.
2. **Indirect page-label rule values** — `Document::page_labels` resolves an
   indirect `/P`, `/S` or `/St` inside a `/PageLabels` rule dictionary instead
   of silently ignoring it; test an indirect prefix/style/start produces the
   expected label.
3. **Indirect link fields** — `Document::links`/`links_on` resolve an indirect
   link `/Subtype`, an action `/S` and annotation `/Contents` through the
   document object table; test an indirect `/Link` subtype, indirect action
   type and indirect contents.
4. **Indirect tagged flag** — `Document::is_tagged` resolves an indirect
   `/MarkInfo /Marked` boolean instead of dropping it as `false`; test both
   indirect true and indirect false.

### Performance

1. **Geospatial page dictionary move** — `Document::geospatial` takes the
   fetched page `Object::Dictionary` by move instead of cloning it before
   reading `/Measure`; measure the allocation delta on a geospatial document.
2. **Page-label formatting** — `Document::page_labels` writes decimal and
   roman/letter labels into the result with `core::fmt::Write` instead of
   allocating a temporary `format!` string per page; measure allocations on a
   generated page-label document.
3. **Annotation subtype conversion** — `Document::annotations_on` converts a
   resolved `/Subtype` name directly to the result `String` instead of
   allocating an intermediate `Vec<u8>`; measure allocations on
   `tests/fixtures/annotations.pdf`.
4. **Borrowed document-part arrays** — `Document::document_parts` walks a
   direct `/DParts` array borrowed from the page-object dictionary instead of
   cloning it before traversal; measure allocations on a document-part test
   document.

### Security

1. **Choice `/Opt` entry cap** — `Field::choices` refuses a `/Opt` array with
   more than 4096 entries with `Error::TooMany { what: "/Opt entries", limit:
   4096 }` before building options; test 4097 entries refused.
2. **Form `/Kids` array cap** — the form field walk refuses a `/Kids` array
   with more than 4096 entries before cloning or recursing; test an oversized
   `/Kids` array twice refused at depth 0.
3. **Pre-clone `/Annots` cap** — `annotation_entries` checks the length of a
   direct `/Annots` array before cloning it, so an oversized array returns
   `Error::TooMany` without an extra copy; test 4097 direct entries refused.
4. **Encoding `/Differences` entry cap** — `Encoding::apply_differences`
   refuses arrays above 4096 entries with `Error::TooMany` instead of walking
   an unbounded caller-owned array; test 4097 entries refused.

## Close — 00:00 CET

Verify clean `main`, green CI, all four crates and npm at the final version,
five GitHub releases per cut, docs.rs 200, and the Pages `build.json` version
and revision; stop on the local clock.
