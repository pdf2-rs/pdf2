# Wasm render time

**Total render time: 51.9 ms** across 133 pages.
_2026-12-22 · macos-aarch64 · commit 1.64.5 · Node v26.15.1 · wasm 2932845 B raw / 1067321 B gzip · load 3.36 ms_

_Host: MacBook-Air.local Darwin/arm64 Apple M3_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| fixtures | 106 | 22.6 |
| corpus | 27 | 29.3 |
| **Total** | **133** | **51.9** |

## History

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Wasm total render time (ms)"
    x-axis [1.62.2, 1.63.0, 1.63.1, 1.63.2, 1.64.0, 1.64.1, 1.64.2, 1.64.3, 1.64.4, 1.64.5]
    y-axis "Render time (ms)" 0 --> 100
    line [66.2, 65.4, 61.9, 59.5, 57.2, 54.5, 55.2, 52.7, 51.6, 51.9]
```

## By group

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af, #0369a1","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Render time by group (ms)"
    x-axis [fixtures, corpus]
    y-axis "Render time (ms)" 0 --> 50
    bar [22.6, 29.3]
```
