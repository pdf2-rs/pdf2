# Corpus render time

**Total render time: 3366.1 ms** across 1410 pages.
_2026-12-19 · macos-aarch64 · commit 1.48.0_

_Host: localhost Darwin/arm64 Apple M3_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| corpus | 27 | 457.3 |
| fixtures | 80 | 27.8 |
| objects-65000 | 1 | 11.7 |
| pages-1 | 1 | 0.1 |
| pages-100 | 100 | 8.4 |
| pages-1000 | 1000 | 88.5 |
| pages-200 | 200 | 17.0 |
| stream-1mb | 1 | 2755.4 |
| **Total** | **1410** | **3366.1** |

## History

```mermaid
xychart-beta
    title "Corpus total render time (ms)"
    x-axis [2026-12-19]
    y-axis "Render time (ms)" 0 --> 5000
    line [3366.1]
```

## By group

```mermaid
xychart-beta
    title "Render time by group (ms)"
    x-axis [corpus, fixtures, objects-65000, pages-1, pages-100, pages-1000, pages-200, stream-1mb]
    y-axis "Render time (ms)" 0 --> 5000
    bar [457.3, 27.8, 11.7, 0.1, 8.4, 88.5, 17.0, 2755.4]
```
