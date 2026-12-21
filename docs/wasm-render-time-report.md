# Wasm render time

**Total render time: 66.2 ms** across 114 pages.
_2026-12-21 · macos-aarch64 · commit 1.62.2 · Node v26.15.1 · wasm 2785531 B raw / 1011578 B gzip · load 3.22 ms_

_Host: MacBook-Air.local Darwin/arm64 Apple M3_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| fixtures | 87 | 30.5 |
| corpus | 27 | 35.7 |
| **Total** | **114** | **66.2** |

## History

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Wasm total render time (ms)"
    x-axis [1.62.2]
    y-axis "Render time (ms)" 0 --> 100
    line [66.2]
```

## By group

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af, #0369a1","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Render time by group (ms)"
    x-axis [fixtures, corpus]
    y-axis "Render time (ms)" 0 --> 50
    bar [30.5, 35.7]
```
