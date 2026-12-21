# Corpus render time

**Total render time: 200.7 ms** across 1411 pages.
_2026-12-21 · linux-x86_64 · commit 416fd72_

_Host: GitHub Actions 1000030652 Linux/X64 INTEL(R) XEON(R) PLATINUM 8573C_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| corpus | 27 | 67.2 |
| fixtures | 81 | 38.4 |
| objects-65000 | 1 | 6.7 |
| pages-1 | 1 | 0.1 |
| pages-100 | 100 | 6.3 |
| pages-1000 | 1000 | 65.8 |
| pages-200 | 200 | 12.5 |
| stream-1mb | 1 | 3.7 |
| **Total** | **1411** | **200.7** |

## History

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Corpus total render time (ms)"
    x-axis [2026-12-21]
    y-axis "Render time (ms)" 0 --> 500
    line [200.7]
```

## By group

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af, #0369a1, #0f766e, #b45309, #6d28d9, #be123c, #4d7c0f, #475569","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Render time by group (ms)"
    x-axis [corpus, fixtures, objects-65000, pages-1, pages-100, pages-1000, pages-200, stream-1mb]
    y-axis "Render time (ms)" 0 --> 100
    bar [67.2, 38.4, 6.7, 0.1, 6.3, 65.8, 12.5, 3.7]
```
