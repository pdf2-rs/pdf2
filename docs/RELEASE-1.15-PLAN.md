# Release window 1.15.0 — Security, Features, Performance, Correctness

Status: **open**, opened 2026-12-15 08:20 CET. The last release is `1.14.4`.
The policy is [`RELEASE-STRATEGY.md`](RELEASE-STRATEGY.md): one theme per
release, in the fixed order Security → Features → Performance → Correctness →
Security, and `main` takes only work matching the open window. This window
closes on the local clock at **11:00**, regardless of branch state; any work
not cut before the cutoff stays for the next window.

## Timed slices

All times local (CET), 2026-12-15. A slice that misses its gate is carried
forward or dropped rather than cutting a mixed release.

| Slot | Window | Cutoff | Work |
| --- | --- | --- | --- |
| 1 | **Security** `1.14.5` | cut complete by 09:00 | Bound total outline tree nodes so a shared `/First` subtree cannot expand exponentially in `Document::outlines`; regression test and gate. |
| 2 | **Features** `1.15.0` | cut complete by 10:00 | F2 from [`RELEASE-1.12-PLAN.md`](RELEASE-1.12-PLAN.md): regenerate a single-line `Tx` widget `/AP /N` from the inherited `/DA` and `/AcroForm /DR` face, keep `/NeedAppearances` off when regenerated, keep the legible fallback/refusals. |
| 3 | **Performance** `1.15.1` | cut complete by 10:35 | One measured win with unchanged output/API: benchmark one hot path, keep only a measured improvement, re-record only if fixture totals move. |
| 4 | **Correctness** `1.15.2` | cut complete by 10:45 | One concrete wrong-output/parser fix with a failing case named in the release notes and a regression test. |
| 5 | **Security** `1.15.3` | cut only if complete by 10:55 | Audit one remaining untrusted-input walk for a resource bound bypass; cut only when a real finding is fixed and gated. |
| 6 | **Close** | 11:00 | Verify `main`, CI, registries, releases and live demo; stop on the clock. |

## Slice acceptance

1. **Outline tree (Security)**: `Document::outlines` shares a total node
   ceiling across nested `outline_children` calls, checks `/First`/`/Next`
   before expansion, and returns `Error::TooMany { what: "outline tree
   nodes", .. }` for a crafted shared-child tree instead of exponentially
   duplicating it. `cargo gate --full` green.
2. **Form appearances (Features)**: for a single-line `Tx` field whose
   inherited `/DA` and `/AcroForm /DR /Font` resolve, `set_text` writes a
   Form XObject `/AP /N` on each widget (BBox, Resources, `/DA` content and
   the value) and does not set `/NeedAppearances true`; `None` regenerates
   when possible and falls back to `/NeedAppearances true` otherwise,
   `Some(true)` keeps the old hand-off, `Some(false)` refuses when it cannot
   regenerate. `forms-fill.pdf` round-trips `Name.First = Ada` through
   `save_incremental` and the reopened page draws the value; existing button
   `/AS` and refusal assertions stay green. Docs and `12.7` ledger row
   updated.
3. **Performance**: a before/after measurement recorded in the release notes
   (micro-benchmark or `pdf2-bench` group), output/API unchanged, `cargo gate
   --full` green; baseline re-recorded only if fixture totals change and the
   reason stated.
4. **Correctness**: the failing case is reproduced before the fix and pinned
   by a regression test; docs/ledger updated where behaviour is documented.
5. **Security**: a named crafted input that previously exceeded a bound now
   errors within the bound; regression test and gate green.

## Close

Verify from current-state evidence — `main` commit and clean tree, latest CI
run, all five registries/releases for the final version, docs.rs status and
live Pages `build.json` revision — then stop on the local clock at 11:00 even
if a branch-PR is still queued.
