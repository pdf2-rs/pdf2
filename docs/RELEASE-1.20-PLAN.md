# Release window 1.20.0-1.22.0 — three multi-feature bundles

Status: **open**, opened 2026-12-16 07:00 CET. The last release is `1.19.0`.
This window closes on the local clock at **00:00 CET (12:00 AM) on
2026-12-17**, regardless of branch state.

Rules for this window:

- At most **three feature releases** (`1.20.0`, `1.21.0`, `1.22.0`) plus one
  **maintenance-only release** (`1.22.1`): feature bundles carry several
  user-visible features, while the maintenance release carries only
  correctness, performance and security work and no features.
- **One feature per pull request**; a release is cut only after its feature
  PRs are green and merged. A bundle with fewer than three green feature PRs
  is not released — carry it into the next bundle or skip the slot.
- Each release is a **Features** window per [`RELEASE-STRATEGY.md`](RELEASE-STRATEGY.md):
  new public API, model or CLI capability, with no breaking API changes and no
  mixed-in silent rendering changes. Fixes required to make a feature work
  travel with that feature's PR and are described under it.
- Before every cut, run the crates.io quota preflight (below). If any crate
  already has 20 versions in the last 24 hours, wait for the oldest to expire;
  do not retry into a 429. The `1.19.0` publish was at 03:12Z on 2026-12-16,
  so the planned slots (10:30Z, 15:00Z, 20:00Z) have headroom once the
  2026-12-15 morning versions age out.
- Every feature PR passes `cargo gate --full` locally and all required checks
  in CI before squash-merge. Every release runs
  `scripts/release.sh <version> --theme features --notes <notes>` and verifies
  all five artefacts from the registries, GitHub Releases, docs.rs and the live
  Pages `build.json`.

## Timed slices

| Slot | Window | Cutoff | Contents |
| --- | --- | --- | --- |
| 1 | **Features `1.20.0`** | feature PRs merged and cut complete by **11:30 CET** | Bundle A: catalog/document metadata model — extensions, requirements, page-piece dictionaries, Info write, `/ID` for new documents |
| 2 | **Features `1.21.0`** | feature PRs merged and cut complete by **16:00 CET** | Bundle B: forms, attachment and page-navigation edits — field flag model, attach embedded file, write page labels, read document parts |
| 3 | **Features `1.22.0`** | feature PRs merged and cut complete by **21:00 CET** | Bundle C: CLI and wasm surface — `pdf2 annotations`, `pdf2 attachments`, wasm structured metadata, wasm page boxes and labels |
| 4 | **Close** | no cuts after **21:00**; stop at **00:00 CET** | Verify `main`, CI, registries, releases, docs.rs and live Pages; stop on the clock even if a branch or PR is still queued |

If Bundle A finishes early, start Bundle B PRs immediately but keep the
`1.20.0` cut at its slot so the next release stays spaced. If a slot misses
its cutoff because a feature PR is not green, drop that slot and merge its
features into the next bundle; the total stays within three feature releases.

### Amendment 09:55 — maintenance release and parallel queues

The original plan spent all three slots on features and left no maintenance
release. The window adds `1.22.1` (theme `maintenance`): correctness, performance
and security fixes only, no features. Feature and maintenance PRs are now
prepared in parallel: one queue never consumes the other's slot, and every
future window reserves at least one maintenance-only release.

## Bundle A — `1.20.0` (Features)

**Theme:** the document model covers the catalog and page dictionaries users
need to inspect a PDF without dropping what the parser already sees.

1. **Extensions dictionary (`7.12`)** — public `DeveloperExtension` and
   `Document::extensions()` reading the catalog `/Extensions` entries
   (`/BaseVersion`, `/ExtensionLevel`), bounded and returning an empty list
   when absent; tests for one and several developer prefixes plus malformed
   entries. Ledger `7.12` moves from unplanned to shipped.
2. **Document requirements (`12.11`)** — public `DocumentRequirement` and
   `Document::requirements()` reading the catalog `/Requirements` array's
   requirement dictionaries (subtype name, version, type/info fields the
   dictionary carries), bounded; tests for present, absent and indirect
   entries. Ledger `12.11` moves to shipped.
3. **Page-piece dictionaries (`14.5`)** — public `PagePiece` and
   `Document::page_piece_info(index)` reading a page's `/PieceInfo`
   application entries with `/LastModified` parsed through `PdfDate` and the
   `/Private` object type; missing or malformed entries are refused rather
   than guessed. Tests in `tests/document.rs`; ledger `14.5` moves to shipped.
4. **Info dictionary write (`14.3`)** — `MutableDocument::set_info_fields`
   writing the standard `/Info` fields through the incremental overlay (one
   object referenced from the trailer), with string encoding, absent-field
   omission, round-trip through `Document::info_fields` and refusal of
   invalid dates; tests in `tests/edit.rs`; ledger `14.3` evidence updated.
5. **`/ID` on new documents (`14.4`)** — `Document::new` emits a deterministic
   first `/ID` string and a changing second string derived from the written
   bytes, using the existing incremental-save rule; a saved new document
   reopens with `Document::identifier()` populated. Tests in `tests/document.rs`
   and `tests/edit.rs`; ledger `14.4` remains partial only for what the
   writer intentionally does not do.

## Bundle B — `1.21.0` (Features)

**Theme:** completing the edit and navigation model for forms, attachments,
page labels and document parts.

1. **Field flag model** — expose the typed form flags beyond read-only,
   required and no-export: `Field::is_multiline`, `is_password`, `is_comb`,
   `is_editable`, `is_multi_select`, `max_length` and `quadding`, plus
   `MutableDocument::set_field_multiline` and `set_field_comb` preserving all
   other `/Ff` bits. Tests in `tests/edit.rs` cover read, write, reopening and
   refusal of non-text fields; ledger `12.7` evidence updated.
2. **Attach an embedded file (`7.11`)** — `MutableDocument::attach_file` adds
   a `/Filespec` with an `/EF` stream and inserts it into the catalog's
   `/Names /EmbeddedFiles` name tree (creating the tree when absent), refusing
   duplicate names and keeping all existing attachments. Reopened
   `Document::embedded_files` and `embedded_file_data` return the new bytes;
   tests in `tests/edit.rs`; ledger `7.11` evidence updated.
3. **Write page labels (`12.4.2`)** — `MutableDocument::set_page_labels` writes
   a catalog `/PageLabels` number tree from a list of label ranges (style,
   prefix, `/St`), replacing any base tree in the overlay; `Document::page_labels`
   round-trips every style and refusal cases (out-of-range start, empty list).
   Tests in `tests/edit.rs`; ledger `12.4` evidence updated.
4. **Document parts read (`14.12`)** — public `DocumentPart` and
   `Document::document_parts()` reading the PDF 2.0 catalog `/DPartRoot` tree
   with a cycle and node-count bound, returning each part's id, parent and
   child ids; absence returns an empty list. Tests in `tests/document.rs`;
   ledger `14.12` moves to shipped.

## Bundle C — `1.22.0` (Features)

**Theme:** make the document model reachable from the CLI and wasm clients.

1. **`pdf2 annotations` CLI** — list every annotation per page (page index,
   object id, subtype, rectangle, contents, `/F` flags) in text and `--json`,
   reusing `Document::annotations()`; missing pages or encrypted input fail
   with the usual CLI exit codes; CLI tests in `crates/pdf2-cli/tests/cli.rs`;
   CLI ledger row updated.
2. **`pdf2 attachments` CLI** — list embedded files (name, description,
   stream id) and `--extract <name>` writing bytes to stdout or `--out` a
   file, reusing `Document::embedded_files`/`embedded_file_data`, with
   refusal of missing names and path collisions; CLI tests; ledger updated.
3. **wasm structured metadata** — expose `infoFields()` and
   `metadataFields()` on `PdfDocument` returning JSON-compatible objects or
   null, mirroring the library's `DocumentInfo`/`XmpMetadata`; update
   `crates/pdf2-wasm/check.mjs` and the API smoke test; wasm budget measured.
4. **wasm page geometry and labels** — expose `pageBoxes(index)` and
   `pageLabels()` on `PdfDocument`, mirroring `Page::boxes` and
   `Document::page_labels`; update `check.mjs`; wasm budget measured.

## Acceptance per feature PR

- Public items have rustdoc; `cargo gate --full` is green, including
  `no_std`, wasm smoke and the benchmarks within the 10% tolerance.
- New tests are deterministic and isolated; no test pins incidental
  defaults. Every public reader has an absent/malformed case, and every
  writer has a reopen round trip and a refusal case.
- Ledger evidence and counts (`cargo run -q -p xtask -- objective` when a
  status changes) are updated in the same PR; any wasm size change updates
  `crates/pdf2-wasm-smoke/smoke.mjs` and `docs/PERFORMANCE.md` with the
  measured numbers.
- A feature PR is merged only after all required checks are green; an
  incomplete feature stays open and does not block the other PRs in its
  bundle.

## Quota preflight and release verification

Run before each cut and confirm all four crates have fewer than 20 versions
in the last 24 hours (oldest version creation time plus 24 hours is the
earliest safe slot):

```sh
now=$(date -u +%s)
for c in pdf2 pdf2-render pdf2-cli pdf2-wasm; do
  curl -fsS -A 'pdf2-release-check' \
    "https://crates.io/api/v1/crates/$c/versions" |
    jq --argjson now "$now" '[.versions[] | select((.created_at | .[0:19] + "Z" | fromdateiso8601) > ($now - 86400))] | length'
done
```

A count of `20` means wait; `19` or fewer means one release may publish. If a
publish returns 429 despite the preflight, stop retrying, record the oldest
version's expiry per crate and resume only after it passes.

At close, verify from current state: clean `main` at the final release commit,
latest `ci.yml` run green, all four crates and npm at the final version, all
five GitHub releases present for each cut version, docs.rs `200`, and the
Pages `build.json` version and revision. Then stop on the clock at 00:00 CET.
