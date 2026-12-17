# Release window 1.35 — through the local 22:00 cutoff (2026-12-17 15:00 → 22:00 CET)

Rules: at most **three releases**, with at least one **maintenance-only** release;
feature releases bundle **10–15 features**, maintenance releases bundle
**3–6 correctness, 3–6 performance and 3–6 security fixes**; every feature and
fix is its own PR; `cargo gate --full` and CI must be green before merge;
crates.io quota preflight before each cut; stop on the local clock at 22:00 CET
regardless of branch state.

| Slot | Release | Theme | Cutoff | Bundle |
|---|---|---|---|---|
| 1 | `1.34.1` | Maintenance (patch) | 17:45 CET | 3 correctness, 3 performance, 3 security fixes, no features |
| 2 | `1.35.0` | Features | 19:45 CET | 10 wasm document/page accessors |
| 3 | `1.36.0` | Features | 20:45 CET | only if at least ten green feature PRs are ready; otherwise skip |

A slot with fewer than the required PRs moves its work to the next window; no
thin feature release and no feature entries in the maintenance release. The
maintenance slot is reserved in parallel and never consumed by the feature
bundle.

## Bundle A — `1.34.1` (Maintenance patch)

### Correctness
1. **Indirect declared page count** — `Document::declared_page_count` resolves an indirect `/Pages /Count`.
2. **Indirect form MaxLen** — `Field::max_length` resolves `/MaxLen` on the field and first widget.
3. **Indirect embedded-file name tree** — `embedded_files` resolves indirect `/Names` and `/Kids` arrays.

### Performance
1. **Transparency page borrow** — `page_uses_transparency` borrows the cached page and resources.
2. **Document parts cycle set** — `document_parts` tracks visited ids in a `BTreeSet`.
3. **Page box resolution** — `box_of` avoids resolving/cloning direct arrays and numeric entries.

### Security
1. **Blend mode cap** — `/BM` arrays are capped at 4096 entries.
2. **Measurement annotation cap** — `measurements` caps direct `/Annots` before resolving it.
3. **Extensions pre-clone cap** — `extensions` caps direct `/Extensions` before resolving it.

## Bundle B — `1.35.0` (Features)

1. wasm `fileSize()`
2. wasm `xrefCount()`
3. wasm `trailerSize()`
4. wasm `isLinearized()`
5. wasm `streamPayloadOffset(number)`
6. wasm `pageLabel(index)`
7. wasm `pageIndexForLabel(label)`
8. wasm `pagesAt(x, y)`
9. wasm `hasOutlines()`
10. wasm `hasForms()`

## Close — 22:00 CET

Verify clean `main`, green CI, all four crates and npm at the final version,
five GitHub releases per cut, docs.rs 200, and the Pages `build.json` version
and revision; stop on the local clock.
