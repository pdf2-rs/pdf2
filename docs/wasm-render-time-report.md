# Wasm render time

**Total render time: 783.6 ms** across 480 pages.
_2027-01-02 · macos-aarch64 · commit 1.96.1 · Node v26.15.1 · wasm 10333829 B raw / 3813393 B gzip · load 7.59 ms_

_Host: localhost Darwin/arm64 Apple M3_

| Group | Pages | Render time (ms) |
| --- | ---: | ---: |
| fixtures | 453 | 41.8 |
| corpus | 27 | 741.8 |
| **Total** | **480** | **783.6** |

## History

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Wasm total render time (ms)"
    x-axis [1.59.1, 1.60.0, 1.60.1, 1.60.2, 1.61.0, 1.61.1, 1.61.2, 1.62.0, 1.62.1, 1.70.2, 1.70.3, 1.72.2, 1.73.0, 1.74.0, 1.75.0, 1.76.1, 1.77.0, 1.77.1, 1.78.0, 1.78.1, 1.79.0, 1.79.1, 1.80.0, 1.80.1, 1.82.1, 1.83.0, 1.83.1, 1.84.0, 1.84.1, 1.85.0, 1.85.1, 1.86.0, 1.87.0, 1.87.1, 1.88.0, 1.88.1, 1.89.0, 1.89.1, 1.90.0, 1.90.1, 1.91.0, 1.91.1, 1.92.0, 1.92.1, 1.93.0, 1.93.1, 1.94.0, 1.94.1, 1.95.0, 1.95.1, 1.95.2, 1.95.3, 1.96.0, 1.96.1]
    y-axis "Render time (ms)" 0 --> 1000
    line [134.5, 99.8, 75.7, 70.5, 69.8, 66.8, 65.5, 72.6, 74.3, 50.8, 51.2, 48.5, 48.9, 50.2, 49.3, 50.2, 49.4, 49.9, 49.7, 50.7, 48.8, 50.7, 49.2, 51.7, 759.8, 788.4, 767.5, 761.3, 793.9, 795.5, 788.4, 793.9, 779.0, 791.8, 781.4, 780.7, 785.0, 778.4, 778.7, 776.6, 776.3, 785.9, 788.6, 796.0, 773.3, 795.3, 790.9, 768.6, 765.2, 786.4, 780.8, 784.2, 772.1, 783.6]
```

## By group

```mermaid
%%{init: {"theme":"base","xyChart":{"showDataLabel":true},"themeVariables":{"xyChart":{"plotColorPalette":"#1e40af, #0369a1","dataLabelColor":"#111827"}}}}%%
xychart-beta
    title "Render time by group (ms)"
    x-axis [fixtures, corpus]
    y-axis "Render time (ms)" 0 --> 1000
    bar [41.8, 741.8]
```
