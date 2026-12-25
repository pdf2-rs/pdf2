# Wasm render time

**Total render time: 52.6 ms** across 386 pages.
_2026-12-25 · macos-aarch64 · commit 1.81.0 · Node v26.15.1 · wasm 9028507 B raw / 3293483 B gzip · load 8.05 ms_

_Host: MacBook-Air.local Darwin/arm64 Apple M3_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| fixtures | 359 | 27.6 |
| corpus | 27 | 25.0 |
| **Total** | **386** | **52.6** |

## History

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Wasm total render time (ms)"
    x-axis [1.62.2, 1.63.0, 1.63.1, 1.63.2, 1.64.0, 1.64.1, 1.64.2, 1.64.3, 1.64.4, 1.64.5, 1.65.0, 1.65.1, 1.65.2, 1.66.0, 1.66.1, 1.66.2, 1.67.0, 1.67.1, 1.67.2, 1.68.0, 1.68.1, 1.68.2, 1.69.0, 1.69.1, 1.69.2, 1.70.0, 1.70.1, 1.71.0, 1.71.1, 1.71.2, 1.72.0, 1.72.1, 1.81.0]
    y-axis "Render time (ms)" 0 --> 100
    line [66.2, 65.4, 61.9, 59.5, 57.2, 54.5, 55.2, 52.7, 51.6, 51.9, 53.0, 53.1, 51.5, 52.5, 51.3, 52.2, 53.6, 53.7, 53.3, 54.0, 52.6, 52.3, 51.8, 52.2, 51.8, 51.0, 51.1, 51.0, 50.8, 50.6, 50.4, 51.1, 52.6]
```

## By group

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af, #0369a1","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Render time by group (ms)"
    x-axis [fixtures, corpus]
    y-axis "Render time (ms)" 0 --> 50
    bar [27.6, 25.0]
```
