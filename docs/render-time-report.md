# Corpus render time

**Total render time: 638.1 ms** across 1410 pages.
_2026-12-20 · macos-aarch64 · commit 1.50.1_

_Host: localhost Darwin/arm64 Apple M3_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| corpus | 27 | 467.0 |
| fixtures | 80 | 28.1 |
| objects-65000 | 1 | 11.4 |
| pages-1 | 1 | 0.1 |
| pages-100 | 100 | 8.4 |
| pages-1000 | 1000 | 88.2 |
| pages-200 | 200 | 17.0 |
| stream-1mb | 1 | 17.8 |
| **Total** | **1410** | **638.1** |

## History

```mermaid
xychart-beta
    title "Corpus total render time (ms)"
    x-axis [2026-12-19, 2026-12-19, 2026-12-19, 2026-12-19, 2026-12-20, 2026-12-20]
    y-axis "Render time (ms)" 0 --> 5000
    line [3366.1, 3444.9, 969.1, 966.8, 668.2, 638.1]
```

## By group

```mermaid
xychart-beta
    title "Render time by group (ms)"
    x-axis [corpus, fixtures, objects-65000, pages-1, pages-100, pages-1000, pages-200, stream-1mb]
    y-axis "Render time (ms)" 0 --> 500
    bar [467.0, 28.1, 11.4, 0.1, 8.4, 88.2, 17.0, 17.8]
```
