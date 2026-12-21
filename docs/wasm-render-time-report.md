# Wasm render time

**Total render time: 134.5 ms** across 108 pages.
_2026-12-21 · macos-aarch64 · commit 1.59.1 · Node v26.15.1 · wasm 2490686 B raw / 908799 B gzip · load 6.36 ms_

_Host: localhost Darwin/arm64 Apple M3_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| fixtures | 81 | 52.3 |
| corpus | 27 | 82.2 |
| **Total** | **108** | **134.5** |

## History

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Wasm total render time (ms)"
    x-axis [1.59.1]
    y-axis "Render time (ms)" 0 --> 200
    line [134.5]
```

## By group

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af, #0369a1","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Render time by group (ms)"
    x-axis [fixtures, corpus]
    y-axis "Render time (ms)" 0 --> 100
    bar [52.3, 82.2]
```
