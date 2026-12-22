# Wasm render time

**Total render time: 61.9 ms** across 118 pages.
_2026-12-22 · macos-aarch64 · commit 1.63.1 · Node v26.15.1 · wasm 2839568 B raw / 1031536 B gzip · load 3.35 ms_

_Host: MacBook-Air.local Darwin/arm64 Apple M3_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| fixtures | 91 | 28.7 |
| corpus | 27 | 33.2 |
| **Total** | **118** | **61.9** |

## History

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Wasm total render time (ms)"
    x-axis [1.62.2, 1.63.0, 1.63.1]
    y-axis "Render time (ms)" 0 --> 100
    line [66.2, 65.4, 61.9]
```

## By group

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af, #0369a1","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Render time by group (ms)"
    x-axis [fixtures, corpus]
    y-axis "Render time (ms)" 0 --> 50
    bar [28.7, 33.2]
```
