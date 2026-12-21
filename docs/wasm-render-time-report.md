# Wasm render time

**Total render time: 70.5 ms** across 108 pages.
_2026-12-21 · macos-aarch64 · commit 1.60.2 · Node v26.15.1 · wasm 2612215 B raw / 948319 B gzip · load 3.01 ms_

_Host: localhost Darwin/arm64 Apple M3_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| fixtures | 81 | 27.7 |
| corpus | 27 | 42.8 |
| **Total** | **108** | **70.5** |

## History

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Wasm total render time (ms)"
    x-axis [1.59.1, 1.60.0, 1.60.1, 1.60.2]
    y-axis "Render time (ms)" 0 --> 200
    line [134.5, 99.8, 75.7, 70.5]
```

## By group

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af, #0369a1","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Render time by group (ms)"
    x-axis [fixtures, corpus]
    y-axis "Render time (ms)" 0 --> 50
    bar [27.7, 42.8]
```
