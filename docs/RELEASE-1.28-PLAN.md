# Release window 1.28 — seven hours (2026-12-16 16:45 → 2026-12-17 00:00 CET)

Rules: at most **three releases**, with at least one **maintenance-only** release;
feature releases bundle **10–15 features**, maintenance releases bundle
**3–6 correctness, 3–6 performance and 3–6 security fixes**; every feature and
fix is its own PR; `cargo gate --full` and CI must be green before merge;
crates.io quota preflight (fewer than 20 versions per crate in the last
24 hours) before each cut; stop on the local clock at 00:00 CET regardless of
branch state.

Maintenance releases are **patch** releases on the current minor line
(`1.28.1`, never a new minor such as `1.29.0`); feature releases are minor
bumps (`1.28.0`, `1.29.0`). `scripts/release.sh` rejects a maintenance release
that does not bump only the patch component.

| Slot | Release | Theme | Cutoff | Bundle |
|---|---|---|---|---|
| 1 | `1.28.0` | Features | 20:30 CET | CLI destinations, open action, document parts, page pieces, associated files, output intents, viewer preferences; wasm documentParts, associatedFiles, permissions |
| 2 | `1.28.1` | Maintenance (patch) | 23:00 CET | 3 correctness, 3 performance, 3 security fixes, no features |
| 3 | `1.29.0` | Features | 23:45 CET | only if at least ten green feature PRs are ready; otherwise skip |

A slot with fewer than the required PRs moves its work to the next window; no
thin feature release and no feature entries in the maintenance release. The
maintenance slot is reserved in parallel and never consumed by the feature
bundle.

## Bundle A — `1.28.0` (Features)

1. **CLI `pdf2 destinations`** — list named destinations (name, page, kind) in
   text and `--json`, reusing `Document::named_destinations`.
2. **CLI `pdf2 open-action`** — print the catalog `/OpenAction` (URI, GoTo or
   other action) in text and JSON, or report absence.
3. **CLI `pdf2 parts`** — print PDF 2.0 `/DPartRoot` document parts with ids,
   parent and children in text and JSON.
4. **CLI `pdf2 pieces`** — list `/PieceInfo` application entries for one page
   or `--all`, including `/LastModified` and `/Private` type.
5. **CLI `pdf2 associated-files`** — list catalog and page `/AF` files with
   scope, filename, description, relationship and stream object id.
6. **CLI `pdf2 intents`** — print catalog `/OutputIntents` with subtype,
   identifiers, condition and registry in text and JSON.
7. **CLI `pdf2 viewer`** — print `/ViewerPreferences` flags and modes in text
   and JSON, or report absence.
8. **wasm `documentParts()`** — return the document-part hierarchy as an array
   of `{id, parent, children}` objects.
9. **wasm `associatedFiles()`** — return catalog and page associated files as
   `{page, filename, description, relationship, stream}` objects.
10. **wasm `permissions()`** — return a structured permission object decoded
    from `/P` (`print`, `modify`, `copy`, `annotate`, `fillForms`,
    `accessibility`, `assemble`, `highQualityPrint`) or `null`.

## Bundle B — `1.28.1` (Maintenance patch)

No `Added` entries; three correctness, three performance and three security
PRs.

### Correctness
1. Page-box setters normalise a `Rect` whose public coordinates are inverted
   before writing `/MediaBox`/`/CropBox`/`/TrimBox`/`/BleedBox`/`/ArtBox`.
2. `set_field_flag` resolves an indirect `/Ff` value before preserving its bits,
   so a second flag edit cannot drop flags from an indirect dictionary.
3. `Document::measurements` refuses `/Annots` arrays above 4096 entries with
   `Error::TooMany` instead of silently truncating the measurement list.

### Performance
1. `Document::page_content` reuses the first decoded content stream as the
   output buffer for multi-stream pages instead of allocating and copying it
   into a fresh vector.
2. `Document::page_boxes` moves the fetched parent/page dictionary instead of
   cloning it twice while walking the `/Parent` chain.
3. `MutableDocument::page` walks only to the requested page index instead of
   cloning every page in the document and dropping the rest.

### Security
1. `/AF` arrays on catalogs and pages are capped at 4096 entries with
   `Error::TooMany { what: "/AF entries", limit: 4096 }`.
2. A page's `/Contents` array is capped at 4096 content streams with
   `Error::TooMany { what: "page content streams", limit: 4096 }`.
3. `/DParts` child arrays are capped at 4096 entries before walk recursion, so
   inline dictionary children cannot bypass the document-parts node bound.

## Close — 00:00 CET

Verify clean `main`, green CI, all four crates and npm at the final version,
five GitHub releases per cut, docs.rs 200, and the Pages `build.json` version
and revision; stop on the local clock.
