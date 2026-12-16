# Release window 1.23 — six hours (2026-12-16 12:00 → 18:00 CET)

Rules: at most **three releases**, each bundling multiple features except the
reserved maintenance-only release; every feature is its own PR; `cargo gate
--full` and CI green before merge; crates.io quota preflight (fewer than 20
versions per crate in the last 24 hours) before each cut; stop on the local
clock at 18:00 CET regardless of branch state.

| Slot | Release | Theme | Cutoff | Bundle |
|---|---|---|---|---|
| 1 | `1.23.0` | Features | 14:30 CET | `12.9` measurement properties, `12.10` geospatial features, `O` fragment identifiers, `Q` page transparency determination |
| 2 | `1.23.1` | Maintenance | 16:30 CET | one correctness, one performance, one security PR (no `Added` entries) |
| 3 | `1.24.0` | Features | 17:30 CET | only if at least two green feature PRs are ready; otherwise skip |

A slot that has fewer than the required PRs moves its work to the next window;
no single-feature release, and no feature entries in the maintenance release.

## Bundle A — `1.23.0` (Features)

1. **Measurement properties (`12.9`)** — public `Measurement`/`MeasureKind` and
   `Document::measurements(page)` read page `/Measure` dictionaries (scale
   ratio, units, subtype), resolving indirect values; absent returns empty.
2. **Geospatial features (`12.10`)** — public `Geospatial` and
   `Document::geospatial(page)` read `/GEO`/`/LPTS`/`/GPTS` bounds and
   coordinate arrays with bounded lengths; absent returns `None`.
3. **Fragment identifiers (`O`)** — `Document::fragment_destination(uri)`
   parses `#page=<n>` and `#<name>` fragments on a destination URI and resolves
   them through the existing page/named-destination resolver; tests for page,
   named, malformed and absent fragments.
4. **Page transparency determination (`Q`)** — `Document::page_uses_transparency(index)`
   reports whether a page's content and reachable resources request
   transparency (non-opaque `/ExtGState` alpha or soft mask, non-Normal blend,
   transparency group, masked image), with tests on `alpha.pdf`, `soft-mask.pdf`
   and an opaque fixture.

## Bundle B — `1.23.1` (Maintenance)

One correctness, one performance and one security PR minimum; no features.

## Close — 18:00 CET

Verify clean `main`, green CI, all four crates and npm at the final version,
five GitHub releases per cut, docs.rs 200, and the Pages `build.json` version
and revision; stop on the local clock.
