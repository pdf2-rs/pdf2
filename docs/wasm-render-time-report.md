# Wasm render time

**Total render time: 99.8 ms** across 108 pages.
_2026-12-21 · macos-aarch64 · commit 1.60.0 · Node v26.15.1 · wasm 2578174 B raw / 942491 B gzip · load 3.10 ms_

_Host: localhost Darwin/arm64 Apple M3_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| fixtures | 81 | 37.5 |
| corpus | 27 | 62.3 |
| **Total** | **108** | **99.8** |

## History

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Wasm total render time (ms)"
    x-axis [1.59.1, 1.60.0]
    y-axis "Render time (ms)" 0 --> 200
    line [134.5, 99.8]
```

## By group

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af, #0369a1","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Render time by group (ms)"
    x-axis [fixtures, corpus]
    y-axis "Render time (ms)" 0 --> 100
    bar [37.5, 62.3]
```
