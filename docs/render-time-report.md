# Corpus render time

**Total render time: 644.9 ms** across 1410 pages.
_2026-12-20 · macos-aarch64 · commit 1.52.0_

_Host: localhost Darwin/arm64 Apple M3_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| corpus | 27 | 471.4 |
| fixtures | 80 | 29.5 |
| objects-65000 | 1 | 11.5 |
| pages-1 | 1 | 0.1 |
| pages-100 | 100 | 8.5 |
| pages-1000 | 1000 | 89.2 |
| pages-200 | 200 | 17.0 |
| stream-1mb | 1 | 17.7 |
| **Total** | **1410** | **644.9** |

## History

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Corpus total render time (ms)"
    x-axis [2026-12-19, 2026-12-19, 2026-12-19, 2026-12-19, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20, 2026-12-20]
    y-axis "Render time (ms)" 0 --> 5000
    line [3366.1, 3444.9, 969.1, 966.8, 668.2, 638.1, 641.7, 642.1, 644.9]
```

## By group

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af, #0369a1, #0f766e, #b45309, #6d28d9, #be123c, #4d7c0f, #475569","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Render time by group (ms)"
    x-axis [corpus, fixtures, objects-65000, pages-1, pages-100, pages-1000, pages-200, stream-1mb]
    y-axis "Render time (ms)" 0 --> 500
    bar [471.4, 29.5, 11.5, 0.1, 8.5, 89.2, 17.0, 17.7]
```
