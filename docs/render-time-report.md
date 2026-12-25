# Corpus render time

**Total render time: 45.6 ms** across 1687 pages.
_2026-12-25 · macos-aarch64 · commit 1.81.0_

_Host: MacBook-Air.local Darwin/arm64 Apple M3_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| corpus | 27 | 15.0 |
| fixtures | 357 | 10.2 |
| objects-65000 | 1 | 1.1 |
| pages-1 | 1 | 0.0 |
| pages-100 | 100 | 1.3 |
| pages-1000 | 1000 | 14.2 |
| pages-200 | 200 | 2.6 |
| stream-1mb | 1 | 1.2 |
| **Total** | **1687** | **45.6** |

## History

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Corpus total render time (ms)"
    x-axis [2026-12-22, 2026-12-25]
    y-axis "Render time (ms)" 0 --> 100
    line [51.9, 45.6]
```

## By group

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af, #0369a1, #0f766e, #b45309, #6d28d9, #be123c, #4d7c0f, #475569","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Render time by group (ms)"
    x-axis [corpus, fixtures, objects-65000, pages-1, pages-100, pages-1000, pages-200, stream-1mb]
    y-axis "Render time (ms)" 0 --> 20
    bar [15.0, 10.2, 1.1, 0.0, 1.3, 14.2, 2.6, 1.2]
```
