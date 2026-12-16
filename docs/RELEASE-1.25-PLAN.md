# Release window 1.25 — six hours (2026-12-16 13:15 → 19:15 CET)

Rules: at most **three releases**, each bundling multiple features except the
reserved maintenance-only release; every feature is its own PR; `cargo gate
--full` and CI green before merge; crates.io quota preflight (fewer than 20
versions per crate in the last 24 hours) before each cut; stop on the local
clock at 19:15 CET regardless of branch state.

| Slot | Release | Theme | Cutoff | Bundle |
|---|---|---|---|---|
| 1 | `1.25.0` | Features | 15:15 CET | CLI `measurements`, CLI `geospatial`, CLI `transparency`, wasm `measurements`, wasm `geospatial` |
| 2 | `1.25.1` | Maintenance | 17:15 CET | PDF date calendar validation, empty-filter decode copy removal, transparency resource caps |
| 3 | `1.26.0` | Features | 18:45 CET | only if at least two green feature PRs are ready; otherwise skip |

A slot with fewer than the required PRs moves its work to the next window; no
single-feature release, and no feature entries in the maintenance release.
The maintenance slot is reserved in parallel and never consumed by the
feature bundle.

## Bundle A — `1.25.0` (Features)

1. **CLI `pdf2 measurements`** — list page and annotation measurement
   dictionaries (`subtype`, scale ratio) for one page or `--all`, in text and
   `--json`, reusing `Document::measurements`.
2. **CLI `pdf2 geospatial`** — print a page's `/GEO` measure dictionary:
   bounds, GCS/DCS, PDU, GPTS, LPTS and PCSM, in text and `--json`, with an
   absent/malformed case.
3. **CLI `pdf2 transparency`** — report whether each page requests transparency
   (`Document::page_uses_transparency`) for one page or `--all`, text and JSON.
4. **wasm `measurements(index)`** — return the measurement entries for a page
   as an array of `{subtype, scaleRatio}` objects.
5. **wasm `geospatial(index)`** — return the geospatial dictionary as an object
   or `null` (bounds, gcs, dcs, pdu, gpts, lpts, pcsm).

## Bundle B — `1.25.1` (Maintenance)

One correctness, one performance and one security PR; no features.

1. **Correctness** — PDF date parsing rejects impossible calendar days
   (`2026-02-30`, `2026-04-31`) while accepting leap days.
2. **Performance** — unfiltered streams stop copying the decoded bytes twice
   in `decode_stream_with_limit`; benchmark allocations and bytes drop.
3. **Security** — transparency resource walks cap `/ExtGState` and `/XObject`
   entries at 4096 with `Error::TooMany`.

## Close — 19:15 CET

Verify clean `main`, green CI, all four crates and npm at the final version,
five GitHub releases per cut, docs.rs 200, and the Pages `build.json` version
and revision; stop on the local clock.
