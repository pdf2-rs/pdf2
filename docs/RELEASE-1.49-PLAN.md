# Shift plan — 2026-12-19 22:45–2026-12-20 06:00 CET

Window: **7h15m**, stopping on the local clock at **06:00 CET**. The last cut
was `1.48.0` (features, 2026-12-19 21:20 CET). This shift starts with the
pending maintenance bundle `1.48.1`, then alternates feature and maintenance
releases. Every release includes measured performance work and records the
release host's corpus render wall time in `README.md`.

| # | Release | Theme | Bundle | Cut target |
|---|---|---|---|---|
| 1 | `1.48.1` | Maintenance | 3 correctness + **5 performance** + 3 security | 23:35 CET |
| 2 | `1.49.0` | Features + performance | 10 features + **2 performance** | 01:15 CET |
| 3 | `1.49.1` | Maintenance | 3 correctness + **5 performance** + 3 security | 03:00 CET |
| 4 | `1.50.0` | Features + performance (conditional) | 10 fresh features + **2 performance** | 04:40 CET |
| 5 | `1.50.1` | Maintenance (conditional) | 3 correctness + **5 performance** + 3 security | 05:35 CET |

A slot missing its minimum bundle is skipped and carried to the next window;
the clock, not a fixed release count, is the cap, together with crates.io's
20-versions-per-crate / 24-hour limit.

## Rules carried over and updated

- Releases are serialized and themed. One feature per PR; maintenance splits
  correctness, performance and security into separate PRs. No thin or mixed
  PRs. Per the user's request for this shift, **every release carries at least
  one measured performance improvement**: feature releases add one or two
  performance PRs beside their feature bundle and list them under
  `Performance`; maintenance releases carry 5–6 performance PRs.
- Every performance PR reports measured before/after numbers in its commit
  message, PR body and `CHANGELOG.md`: workload, command, machine, repetitions
  and median. Require ≥10% on the named metric; output stays byte-identical and
  the corpus aggregate and benchmark gate do not regress.
- Wall-clock history is visible in `README.md`: `scripts/release.sh` runs
  `pdf2-bench --render-report docs --render-readme README.md` after bumping the
  group version, with `PDF2_BENCH_LABEL=<version>` and a stable
  `PDF2_BENCH_HOST` (host name, OS/arch, CPU model). The script commits
  `docs/render-time-history.json`, `render-time-report.md`,
  `render-time.svg`, `render-time-current.json` and the generated README table
  and Mermaid graph. The scheduled CI report remains host-labelled and is not
  mixed into the release series.
- crates.io quota preflight before every cut: fewer than 20 versions per crate
  in the trailing 24 hours. At 22:45 CET the trailing window holds 11 versions
  (`1.43.0`–`1.48.0`); `1.42.1` rolls off at 23:37 and the older points roll
  off through the shift. Re-check immediately before each cut.
- `scripts/release.sh <version> --theme <theme> --notes <file>` performs the
  mechanical release: bump, render-time history, `cargo gate --full`, release
  PR, main CI and Pages wait, five tags one per push, and verification from
  crates.io, npm, GitHub releases, docs.rs and the Pages `build.json`.
- New hand-written files stay at 500 lines or fewer; legacy files never grow
  past their `docs/file-lengths.tsv` allowance. Wasm-touching PRs re-measure
  npm and demo bundle budgets in `docs/PERFORMANCE.md` and record the figures.
- Never commit private PDFs or filenames; use generated fixtures under
  `tests/fixtures/` and opaque IDs for local corpus measurements.
- Stop on the local clock at **06:00 CET**; leave unfinished work on its branch.

## Phase 0 — baseline and render-history visibility (22:45–23:05 CET)

1. Confirm `main` is clean at `98cf8f2`, `cargo run -q -p xtask -- versions`
   agrees, and the latest `main` CI run is green.
2. Land the README render-history infrastructure and the 1.48.0 baseline
   measurement; verify `cargo gate --full` and the generated README block.
3. Re-check the crates.io trailing window for all four shipped crates.

## Bundle A — `1.48.1` (Maintenance)

Correctness (3): one PR each, round-trip/regression test.

1. Reject a non-boolean `/MarkInfo /Marked` value instead of treating it as
   false (`src/structure.rs`).
2. Preserve unrelated `/Trans` keys when editing style or duration.
3. Reject a negative `/PageLabels` number-tree key instead of skipping it.

Performance (5): one PR each, measured ≥10% on a generated workload,
byte-identical output. Buffered CLI output candidates: `pdf2 transparency`,
`pdf2 page-content-count`, `pdf2 measurements`, `pdf2 search`, `pdf2 glyphs`
or `pdf2 spans`; choose the five with the clearest measured win.

Security (3): one PR each, bounded traversal/allocation with a regression test.

1. Cap `/Measure` text fields or numerically parsed values at 4096 bytes.
2. Cap geospatial coordinate-system names/PDU entries at 4096 bytes.
3. Cap `/Extensions` developer/version names at 4096 bytes.

## Bundle B — `1.49.0` (Features + performance)

Ten features, one PR each, library and wasm coverage where visible:

1. `pageLinkUriCount(index)`.
2. `pageLinkGotoCount(index)`.
3. `documentOutlineDepth()`.
4. `outlineTitles()`.
5. `namedDestinationNames()`.
6. `formFieldNames()`.
7. `pageAnnotationCount`/existing reader parity check or `pageHasTransparency`.
8. `clearOpenAction()`.
9. `setAnnotationSubject(index, value)`.
10. `setAnnotationFlags(index, flags)`.

Plus two measured performance PRs from the next buffered CLI candidates or a
library allocation win, with before/after numbers and README history.

## Bundle C — `1.49.1` (Maintenance)

Three correctness + five measured performance + three security PRs. Carry
forward any unmerged correctness/security candidates above and pick the next
five unbuffered CLI listings (for example `pdf2 metadata-fields`,
`pdf2 extensions`, `pdf2 geospatial`, `pdf2 page-rotation`,
`pdf2 page-content-count`, `pdf2 search`, `pdf2 spans`) with ≥10% measured
wins.

## Bundle D/E — conditional `1.50.0` and `1.50.1`

If bundles A–C are green before 04:00 CET, repeat the feature-plus-two-
performance bundle for `1.50.0` and the maintenance bundle for `1.50.1`;
otherwise close the shift after recording the last release. Each cut still
passes the quota preflight and updates README render history.
