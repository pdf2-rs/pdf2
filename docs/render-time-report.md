# Corpus render time

**Total render time: 668.2 ms** across 1410 pages.
_2026-12-20 · macos-aarch64 · commit 1.50.0_

_Host: localhost Darwin/arm64 Apple M3_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| corpus | 27 | 485.8 |
| fixtures | 80 | 28.3 |
| objects-65000 | 1 | 11.4 |
| pages-1 | 1 | 0.1 |
| pages-100 | 100 | 8.5 |
| pages-1000 | 1000 | 88.9 |
| pages-200 | 200 | 17.1 |
| stream-1mb | 1 | 28.0 |
| **Total** | **1410** | **668.2** |

## History

```mermaid
xychart-beta
    title "Corpus total render time (ms)"
    x-axis [2026-12-19, 2026-12-19, 2026-12-19, 2026-12-19, 2026-12-20]
    y-axis "Render time (ms)" 0 --> 5000
    line [3366.1, 3444.9, 969.1, 966.8, 668.2]
```

## By group

```mermaid
xychart-beta
    title "Render time by group (ms)"
    x-axis [corpus, fixtures, objects-65000, pages-1, pages-100, pages-1000, pages-200, stream-1mb]
    y-axis "Render time (ms)" 0 --> 500
    bar [485.8, 28.3, 11.4, 0.1, 8.5, 88.9, 17.1, 28.0]
```
