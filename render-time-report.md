# Corpus render time

**Total render time: 1528.0 ms** across 1742 pages.
_2026-12-28 · linux-x86_64 · commit de66659_

_Host: GitHub Actions 1000047071 Linux/X64 Intel(R) Xeon(R) 6975P-C_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| corpus | 27 | 1451.6 |
| fixtures | 412 | 28.8 |
| objects-65000 | 1 | 2.4 |
| pages-1 | 1 | 0.0 |
| pages-100 | 100 | 3.1 |
| pages-1000 | 1000 | 34.2 |
| pages-200 | 200 | 6.3 |
| stream-1mb | 1 | 1.6 |
| **Total** | **1742** | **1528.0** |

## History

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Corpus total render time (ms)"
    x-axis [2026-12-28]
    y-axis "Render time (ms)" 0 --> 2000
    line [1528.0]
```

## By group

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af, #0369a1, #0f766e, #b45309, #6d28d9, #be123c, #4d7c0f, #475569","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Render time by group (ms)"
    x-axis [corpus, fixtures, objects-65000, pages-1, pages-100, pages-1000, pages-200, stream-1mb]
    y-axis "Render time (ms)" 0 --> 2000
    bar [1451.6, 28.8, 2.4, 0.0, 3.1, 34.2, 6.3, 1.6]
```
