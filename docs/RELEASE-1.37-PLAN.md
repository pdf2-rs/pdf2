# Shift plan — 2026-12-18 00:25–12:00 CET

Window: **11h35m**, stopping on the local clock at 12:00 CET. Last cut:
`1.36.2` (maintenance, 2026-12-17 23:53 CET). The next window opens on
**Features**; the shift is capped at **3 releases**, with at least one
maintenance-only release.

| # | Release | Theme | Bundle | Target |
|---|---|---|---|---|
| 1 | `1.37.0` | Features | 10–15 features, one PR each | 05:30 CET |
| 2 | `1.37.1` | Maintenance | 3–6 correctness + 3–6 performance + 3–6 security fixes, one PR each | 09:30 CET |
| 3 | `1.38.0` | Features | Conditional: only if 10–15 green feature PRs are ready by 10:30 CET | 11:15 CET |

Rules carried over:

- Feature releases are minor and bundle **10–15 features**, each in its own
  pull request; maintenance releases are patch and carry **3–6 fixes per
  theme**, each fix in its own pull request. No features in a maintenance
  release, and no maintenance entries in a feature release.
- A slot with fewer than the required green pull requests is skipped; its
  work moves to the next window. No thin release.
- crates.io quota preflight before each cut; releases stay capped at 2–3 for
  the shift.
- Every release runs `scripts/release.sh`, which bumps the group version,
  runs `cargo gate --full`, merges the release PR, waits for `main` CI and
  Pages, pushes the five tags one per push, and verifies crates.io, npm,
  GitHub releases, docs.rs and the deployed demo.
- Stop on the local clock at 12:00 CET regardless of branch state.

## Bundle A — `1.37.0` (Features)

**Wasm editing surface** — expose the existing `MutableDocument` operations
one per PR, with `check.mjs` coverage and generated TypeScript declarations:

1. `addPage(content?)`
2. `removePage(index)`
3. `save()` returning the updated document bytes
4. `fillText(field, value, needAppearances?)`
5. `setButton(field, state)`
6. `setDefault(field, value)`
7. `setFieldFlag(field, flag, on)`
8. `setPageMediaBox(index, rect)`
9. `setPageCropBox(index, rect)`
10. `setPageRotation(index, degrees)`
11. `setMetadata(xmpBytes)`
12. `setPageLabels(ranges)`

Each PR touches only its binding, generated declarations, the wasm smoke
test and the matching `docs/FEATURES.md` row; no new dependencies.

## Bundle B — `1.37.1` (Maintenance)

Pick 3–6 green fixes per theme from the current backlog before the cut:

- **Correctness**: page-tree cycle/depth repair, missing `startxref`
  recovery, malformed xref subsection edges (Objective 5); only cases with
  a failing fixture first.
- **Performance**: borrowing direct annotation/link/name-tree arrays instead
  of cloning, and avoiding per-entry string allocations on read paths; each
  must keep the benchmark within its committed tolerance.
- **Security**: remaining unbounded direct dictionary/array caps on the
  reader surface (same 4096-entry pattern as the earlier caps), with a
  bounded-time test per cap.

## Slot 3 — `1.38.0` (Features, conditional)

Only if at least 10 green feature PRs from the next queue (extraction
quality: ligatures, `TJ` kerning and `/Artifact`; CJK CMaps; document model)
are merged before 10:30 CET. Otherwise skip the slot and carry the work to
the next window.

## Close — 12:00 CET

Verify clean `main`, green CI, all four crates and npm at the final version,
five GitHub releases per cut, docs.rs, and the Pages `build.json` version
and revision; stop on the local clock.
