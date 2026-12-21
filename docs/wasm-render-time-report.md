# Wasm render time

**Total render time: 74.3 ms** across 114 pages.
_2026-12-21 · macos-aarch64 · commit 1.62.1 · Node v26.15.1 · wasm 2786835 B raw / 1009826 B gzip · load 3.54 ms_

_Host: localhost Darwin/arm64 Apple M3_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| fixtures | 87 | 34.4 |
| corpus | 27 | 39.9 |
| **Total** | **114** | **74.3** |

## History

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Wasm total render time (ms)"
    x-axis [1.59.1, 1.60.0, 1.60.1, 1.60.2, 1.61.0, 1.61.1, 1.61.2, 1.62.0, 1.62.1]
    y-axis "Render time (ms)" 0 --> 200
    line [134.5, 99.8, 75.7, 70.5, 69.8, 66.8, 65.5, 72.6, 74.3]
```

## By group

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af, #0369a1","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Render time by group (ms)"
    x-axis [fixtures, corpus]
    y-axis "Render time (ms)" 0 --> 50
    bar [34.4, 39.9]
```
