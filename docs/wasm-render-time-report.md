# Wasm render time

**Total render time: 53.1 ms** across 145 pages.
_2026-12-22 · macos-aarch64 · commit 1.65.1 · Node v26.15.1 · wasm 2965634 B raw / 1078448 B gzip · load 3.70 ms_

_Host: MacBook-Air.local Darwin/arm64 Apple M3_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| fixtures | 118 | 25.1 |
| corpus | 27 | 28.0 |
| **Total** | **145** | **53.1** |

## History

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Wasm total render time (ms)"
    x-axis [1.62.2, 1.63.0, 1.63.1, 1.63.2, 1.64.0, 1.64.1, 1.64.2, 1.64.3, 1.64.4, 1.64.5, 1.65.0, 1.65.1]
    y-axis "Render time (ms)" 0 --> 100
    line [66.2, 65.4, 61.9, 59.5, 57.2, 54.5, 55.2, 52.7, 51.6, 51.9, 53.0, 53.1]
```

## By group

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af, #0369a1","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Render time by group (ms)"
    x-axis [fixtures, corpus]
    y-axis "Render time (ms)" 0 --> 50
    bar [25.1, 28.0]
```
