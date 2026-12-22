# Corpus render time

**Total render time: 118.6 ms** across 1447 pages.
_2026-12-22 · macos-aarch64 · commit 1.65.1_

_Host: localhost Darwin/arm64 Apple M3_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| corpus | 27 | 74.8 |
| fixtures | 117 | 10.0 |
| objects-65000 | 1 | 7.9 |
| pages-1 | 1 | 0.0 |
| pages-100 | 100 | 2.1 |
| pages-1000 | 1000 | 16.4 |
| pages-200 | 200 | 3.0 |
| stream-1mb | 1 | 4.3 |
| **Total** | **1447** | **118.6** |

## History

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Corpus total render time (ms)"
    x-axis [2026-12-19, 2026-12-19, 2026-12-19, 2026-12-19, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-21, 2026-12-22, 2026-12-22, 2026-12-22, 2026-12-22, 2026-12-22, 2026-12-22, 2026-12-22, 2026-12-22, 2026-12-22, 2026-12-22, 2026-12-22]
    y-axis "Render time (ms)" 0 --> 5000
    line [3366.1, 3444.9, 969.1, 966.8, 668.2, 638.1, 641.7, 642.1, 644.9, 639.2, 654.5, 649.5, 640.6, 403.1, 395.8, 319.0, 275.1, 234.5, 201.2, 169.8, 112.1, 97.7, 93.1, 91.9, 90.9, 88.3, 89.9, 80.1, 77.5, 78.0, 74.4, 73.9, 67.5, 61.8, 60.2, 61.8, 58.2, 53.8, 55.2, 54.8, 54.6, 52.7, 52.4, 53.3, 53.9, 118.6]
```

## By group

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af, #0369a1, #0f766e, #b45309, #6d28d9, #be123c, #4d7c0f, #475569","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Render time by group (ms)"
    x-axis [corpus, fixtures, objects-65000, pages-1, pages-100, pages-1000, pages-200, stream-1mb]
    y-axis "Render time (ms)" 0 --> 100
    bar [74.8, 10.0, 7.9, 0.0, 2.1, 16.4, 3.0, 4.3]
```
