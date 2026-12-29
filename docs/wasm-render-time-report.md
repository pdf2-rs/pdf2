# Wasm render time

**Total render time: 761.3 ms** across 441 pages.
_2026-12-29 · macos-aarch64 · commit 1.84.0 · Node v26.15.1 · wasm 9682156 B raw / 3592446 B gzip · load 6.13 ms_

_Host: localhost Darwin/arm64 Apple M3_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| fixtures | 414 | 30.8 |
| corpus | 27 | 730.5 |
| **Total** | **441** | **761.3** |

## History

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Wasm total render time (ms)"
    x-axis [1.59.1, 1.60.0, 1.60.1, 1.60.2, 1.61.0, 1.61.1, 1.61.2, 1.62.0, 1.62.1, 1.70.2, 1.70.3, 1.72.2, 1.73.0, 1.74.0, 1.75.0, 1.76.1, 1.77.0, 1.77.1, 1.78.0, 1.78.1, 1.79.0, 1.79.1, 1.80.0, 1.80.1, 1.82.1, 1.83.0, 1.83.1, 1.84.0]
    y-axis "Render time (ms)" 0 --> 1000
    line [134.5, 99.8, 75.7, 70.5, 69.8, 66.8, 65.5, 72.6, 74.3, 50.8, 51.2, 48.5, 48.9, 50.2, 49.3, 50.2, 49.4, 49.9, 49.7, 50.7, 48.8, 50.7, 49.2, 51.7, 759.8, 788.4, 767.5, 761.3]
```

## By group

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af, #0369a1","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Render time by group (ms)"
    x-axis [fixtures, corpus]
    y-axis "Render time (ms)" 0 --> 1000
    bar [30.8, 730.5]
```
