# Release 1.96 plan

The 1.96.0 feature window shipped ten additive capabilities, one per PR, on
2027-01-02. The window was planned from the partial rows in `docs/FEATURES.md`
and the open ranks in `docs/OBJECTIVES.md`; the shared ledger rows and counts
landed with the feature PRs.

## Outcome (2027-01-02)

Released **1.96.0** at commit `353468b1795a30fc8c1454a1718252abdea322cb`
(prep PR `#2060`). Ten feature PRs shipped:

| PR | Feature |
| --- | --- |
| `#2050` | Media clip dictionary details (`13.2.4`) |
| `#2051` | Media rendition dictionary details (`13.2.3.2`) |
| `#2059` | OPI dictionary details (`14.11.7`) |
| `#2053` | Function dictionary details (`7.10`) |
| `#2054` | RichMedia annotation details (`13.7`) |
| `#2052` | Bicubic `/Interpolate` for masked images |
| `#2055` | YCCK `/DCTDecode` images with `/Matte` |
| `#2058` | `ri` and ExtGState `/RI` rendering intents in ICC conversions |
| `#2057` | PDF 2.0 annotation reserved `/F` bits validation |
| `#2056` | PDF 2.0 form field reserved `/Ff` bits validation |

The exact 1.96.0 full gate passed locally: npm **3,850,253 / 3,932,160** gzip
(81,907 B headroom), demo **3,990,821 / 4,096,000** gzip (105,179 B headroom),
browser smoke **525,162 / 542,720** and WASI smoke **535,326 / 552,960**, with
benchmarks within the 10% tolerance. The five tags point at
`353468b1795a30fc8c1454a1718252abdea322cb`; crates.io reports all four crates
**1.96.0**, npm `pdf2-wasm` **1.96.0**, all five GitHub releases exist with
`pdf2-v1.96.0` Latest, docs.rs HTTP **200**, and the live Pages `build.json`
reports **1.96.0** at `353468b1795a`. Main CI on the release commit passed.

## Next cycle

The release strategy sequence continues with a maintenance-only patch
(performance, correctness and security fixes), then a correctness patch. The
next feature window is 1.97.0.

## 1.96.1 maintenance release (2027-01-02)

Released **1.96.1** at commit `a489e5e992307f216ae94dcabcf26a28125477b0`
(prep PR `#2065`). Three maintenance PRs shipped:

| PR | Fix |
| --- | --- |
| `#2062` | Checked `/Differences` code increment in `Encoding::apply_differences` |
| `#2063` | `PdfDate::format` offset overflow on `i16::MIN` |
| `#2064` | Bounded wasm glyph cache (16 pages) |

The exact 1.96.1 full gate passed locally. The five tags point at
`a489e5e992307f216ae94dcabcf26a28125477b0`; crates.io reports all four crates
**1.96.1**, npm `pdf2-wasm` **1.96.1**, all five GitHub releases exist with
`pdf2-v1.96.1` Latest, docs.rs HTTP **200**, and the live Pages `build.json`
reports **1.96.1** at `a489e5e99230`. Main CI on the release commit passed.

The 1.96.2 correctness window was not started: the shift stopped at 11:00
with clean main and green CI.
