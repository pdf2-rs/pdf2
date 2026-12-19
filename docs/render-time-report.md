# Corpus render time

**Total render time: 969.1 ms** across 1410 pages.
_2026-12-19 · macos-aarch64 · commit 1.49.0_

_Host: localhost Darwin/arm64 Apple M3_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| corpus | 27 | 465.4 |
| fixtures | 80 | 28.4 |
| objects-65000 | 1 | 11.6 |
| pages-1 | 1 | 0.1 |
| pages-100 | 100 | 8.6 |
| pages-1000 | 1000 | 89.4 |
| pages-200 | 200 | 17.2 |
| stream-1mb | 1 | 348.6 |
| **Total** | **1410** | **969.1** |

## History

```mermaid
xychart-beta
    title "Corpus total render time (ms)"
    x-axis [2026-12-19, 2026-12-19, 2026-12-19]
    y-axis "Render time (ms)" 0 --> 5000
    line [3366.1, 3444.9, 969.1]
```

## By group

```mermaid
xychart-beta
    title "Render time by group (ms)"
    x-axis [corpus, fixtures, objects-65000, pages-1, pages-100, pages-1000, pages-200, stream-1mb]
    y-axis "Render time (ms)" 0 --> 500
    bar [465.4, 28.4, 11.6, 0.1, 8.6, 89.4, 17.2, 348.6]
```
