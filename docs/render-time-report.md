# Corpus render time

**Total render time: 52.6 ms** across 1462 pages.
_2026-12-22 · macos-aarch64 · commit 1.66.2_

_Host: localhost Darwin/arm64 Apple M3_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| corpus | 27 | 17.3 |
| fixtures | 132 | 10.7 |
| objects-65000 | 1 | 3.7 |
| pages-1 | 1 | 0.0 |
| pages-100 | 100 | 1.3 |
| pages-1000 | 1000 | 14.9 |
| pages-200 | 200 | 2.7 |
| stream-1mb | 1 | 1.8 |
| **Total** | **1462** | **52.6** |

## History

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Corpus total render time (ms)"
    x-axis [2026-12-19, 2026-12-19, 2026-12-19, 2026-12-19, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-22, 2026-12-22, 2026-12-22, 2026-12-22, 2026-12-22, 2026-12-22, 2026-12-22, 2026-12-22, 2026-12-22, 2026-12-22, 2026-12-22, 2026-12-22, 2026-12-22, 2026-12-22, 2026-12-22]
    y-axis "Render time (ms)" 0 --> 5000
    line [3366.1, 3444.9, 969.1, 966.8, 668.2, 638.1, 641.7, 642.1, 644.9, 639.2, 654.5, 649.5, 640.6, 403.1, 395.8, 319.0, 275.1, 234.5, 201.2, 169.8, 112.1, 97.7, 93.1, 91.9, 90.9, 88.3, 89.9, 80.1, 77.5, 78.0, 74.4, 73.9, 67.5, 61.8, 60.2, 61.8, 58.2, 53.8, 55.2, 54.8, 54.6, 52.7, 52.4, 53.3, 53.9, 118.6, 51.0, 52.3, 51.7, 52.6]
```

## By group

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af, #0369a1, #0f766e, #b45309, #6d28d9, #be123c, #4d7c0f, #475569","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Render time by group (ms)"
    x-axis [corpus, fixtures, objects-65000, pages-1, pages-100, pages-1000, pages-200, stream-1mb]
    y-axis "Render time (ms)" 0 --> 20
    bar [17.3, 10.7, 3.7, 0.0, 1.3, 14.9, 2.7, 1.8]
```
