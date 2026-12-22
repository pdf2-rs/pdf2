# Corpus render time

**Total render time: 51.9 ms** across 1462 pages.
_2026-12-22 · macos-aarch64 · commit 1.66.0_

_Host: MacBook-Air.local Darwin/arm64 Apple M3_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| corpus | 27 | 17.7 |
| fixtures | 132 | 10.2 |
| objects-65000 | 1 | 3.7 |
| pages-1 | 1 | 0.0 |
| pages-100 | 100 | 1.3 |
| pages-1000 | 1000 | 14.4 |
| pages-200 | 200 | 2.7 |
| stream-1mb | 1 | 1.8 |
| **Total** | **1462** | **51.9** |

## History

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Corpus total render time (ms)"
    x-axis [2026-12-22]
    y-axis "Render time (ms)" 0 --> 100
    line [51.9]
```

## By group

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af, #0369a1, #0f766e, #b45309, #6d28d9, #be123c, #4d7c0f, #475569","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Render time by group (ms)"
    x-axis [corpus, fixtures, objects-65000, pages-1, pages-100, pages-1000, pages-200, stream-1mb]
    y-axis "Render time (ms)" 0 --> 20
    bar [17.7, 10.2, 3.7, 0.0, 1.3, 14.4, 2.7, 1.8]
```
