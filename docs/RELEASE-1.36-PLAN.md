# Shift plan — 2026-12-17 19:45–02:00 CET

Window: 6h15m. Quota slots in the window: 19:10Z (already open), 22:51Z,
00:15Z; releases are capped at **3** for the shift.

| # | Release | Theme | Bundle | Target |
|---|---|---|---|---|
| 1 | `1.35.1` | Maintenance | 3 correctness + 3 performance + 3 security fixes | 20:30 CET |
| 2 | `1.36.0` | Features | 10 wasm document capability accessors | 22:30 CET |
| 3 | `1.36.1` | Maintenance | Conditional: next 3+3+3 fix bundle if green before 00:30 CET | 00:45 CET |

Rules carried over:

- Feature releases are minor and bundle at least 10 features, each in its own
  pull request; maintenance releases are patch and carry 3–6 fixes per theme,
  each theme in its own pull request.
- No thin release: a slot with fewer than the required green pull requests is
  skipped and the work moves to the next window.
- Every release runs `scripts/release.sh`, which runs the full gate, watches
  CI and Pages, pushes the five tags one per push, and verifies crates.io,
  npm, GitHub releases, docs.rs and the deployed demo.
