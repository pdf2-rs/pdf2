# Wasm render time

**Total render time: 53.3 ms** across 175 pages.
_2026-12-22 · macos-aarch64 · commit 1.67.2 · Node v26.15.1 · wasm 3124926 B raw / 1130819 B gzip · load 3.51 ms_

_Host: MacBook-Air.local Darwin/arm64 Apple M3_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| fixtures | 148 | 26.9 |
| corpus | 27 | 26.4 |
| **Total** | **175** | **53.3** |

## History

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Wasm total render time (ms)"
    x-axis [1.62.2, 1.63.0, 1.63.1, 1.63.2, 1.64.0, 1.64.1, 1.64.2, 1.64.3, 1.64.4, 1.64.5, 1.65.0, 1.65.1, 1.65.2, 1.66.0, 1.66.1, 1.66.2, 1.67.0, 1.67.1, 1.67.2]
    y-axis "Render time (ms)" 0 --> 100
    line [66.2, 65.4, 61.9, 59.5, 57.2, 54.5, 55.2, 52.7, 51.6, 51.9, 53.0, 53.1, 51.5, 52.5, 51.3, 52.2, 53.6, 53.7, 53.3]
```

## By group

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af, #0369a1","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Render time by group (ms)"
    x-axis [fixtures, corpus]
    y-axis "Render time (ms)" 0 --> 50
    bar [26.9, 26.4]
```
