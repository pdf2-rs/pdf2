# Wasm render time

**Total render time: 52.7 ms** across 132 pages.
_2026-12-22 · macos-aarch64 · commit 1.64.3 · Node v26.15.1 · wasm 2924216 B raw / 1064502 B gzip · load 3.37 ms_

_Host: MacBook-Air.local Darwin/arm64 Apple M3_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| fixtures | 105 | 22.6 |
| corpus | 27 | 30.1 |
| **Total** | **132** | **52.7** |

## History

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Wasm total render time (ms)"
    x-axis [1.62.2, 1.63.0, 1.63.1, 1.63.2, 1.64.0, 1.64.1, 1.64.2, 1.64.3]
    y-axis "Render time (ms)" 0 --> 100
    line [66.2, 65.4, 61.9, 59.5, 57.2, 54.5, 55.2, 52.7]
```

## By group

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af, #0369a1","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Render time by group (ms)"
    x-axis [fixtures, corpus]
    y-axis "Render time (ms)" 0 --> 50
    bar [22.6, 30.1]
```
