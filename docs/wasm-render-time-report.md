# Wasm render time

**Total render time: 49.3 ms** across 297 pages.
_2026-12-24 · macos-aarch64 · commit 1.75.0 · Node v26.15.1 · wasm 3750792 B raw / 1356105 B gzip · load 3.50 ms_

_Host: localhost Darwin/arm64 Apple M3_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| fixtures | 270 | 24.9 |
| corpus | 27 | 24.4 |
| **Total** | **297** | **49.3** |

## History

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Wasm total render time (ms)"
    x-axis [1.59.1, 1.60.0, 1.60.1, 1.60.2, 1.61.0, 1.61.1, 1.61.2, 1.62.0, 1.62.1, 1.70.2, 1.70.3, 1.72.2, 1.73.0, 1.74.0, 1.75.0]
    y-axis "Render time (ms)" 0 --> 200
    line [134.5, 99.8, 75.7, 70.5, 69.8, 66.8, 65.5, 72.6, 74.3, 50.8, 51.2, 48.5, 48.9, 50.2, 49.3]
```

## By group

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af, #0369a1","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Render time by group (ms)"
    x-axis [fixtures, corpus]
    y-axis "Render time (ms)" 0 --> 50
    bar [24.9, 24.4]
```
