# Corpus render time

**Total render time: 5830.5 ms** across 1410 pages.
_2026-12-19 · linux-x86_64 · commit f4ccc16_

_Host: GitHub Actions 1000024058 Linux/X64 Intel(R) Xeon(R) 6973P-C_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| corpus | 27 | 752.6 |
| fixtures | 80 | 61.9 |
| objects-65000 | 1 | 18.3 |
| pages-1 | 1 | 0.5 |
| pages-100 | 100 | 43.6 |
| pages-1000 | 1000 | 441.5 |
| pages-200 | 200 | 87.4 |
| stream-1mb | 1 | 4424.8 |
| **Total** | **1410** | **5830.5** |

## History

```mermaid
xychart-beta
    title "Corpus total render time (ms)"
    x-axis [2026-12-19]
    y-axis "Render time (ms)" 0 --> 10000
    line [5830.5]
```

## By group

```mermaid
xychart-beta
    title "Render time by group (ms)"
    x-axis [corpus, fixtures, objects-65000, pages-1, pages-100, pages-1000, pages-200, stream-1mb]
    y-axis "Render time (ms)" 0 --> 5000
    bar [752.6, 61.9, 18.3, 0.5, 43.6, 441.5, 87.4, 4424.8]
```
