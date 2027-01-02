# Proving the renderer right

A golden PNG proves that the renderer still draws what it drew last time. It
cannot prove that what it drew is *correct* — a bug blessed once is a bug
forever. Correctness here comes from a second, independent source of truth: a
fixture whose right answer can be written down from ISO 32000 before the
renderer runs.

`tests/fixtures/calibration.pdf` is that fixture. Its generator
(`tests/fixtures/make_fixtures.py`) states the arithmetic in comments, and
`crates/pdf2-render/tests/calibration.rs` asserts it pixel by pixel, naming the
pixel centre it tests (a probe at `(x, y)` tests `(x + 0.5, y + 0.5)`, because
the scanline samples centres and does not antialias).

## What each page proves

| Page | Clause | What is asserted |
| --- | --- | --- |
| 1 colour | 8.6.4, 8.6.5 | `g`/`rg`/`k` produce the arithmetic bytes: 0.5 gray is 128, 0.25 is 64, `k` uses `R = (1 − c)(1 − k)` |
| 2 caps | 8.4.3.3 | butt stops at the end point, round and square reach half the width, and only square fills the corner past the end |
| 2 joins | 8.4.3.4 | a 90° miter fills the outer square corner, a bevel cuts it |
| 2 dash phase | 8.4.3.6 | `[20 10] 5 d` starts 5 into the first dash: painted 120–135, empty 135–145; `tests/fixtures/odd-dash.pdf` pins `[5]` as `[5 5]` and `[6 2 4]` as `[6 2 4 6 2 4]` (`crates/pdf2-render/tests/rendering_w10.rs`) |
| 2 fill rules | 8.5.3.3 | on identical nested rectangles, non-zero keeps the inner one and even-odd punches it out |
| 2 hairline | 8.4.3.2 | a zero line width draws the one-device-pixel thinnest line (`tests/fixtures/stroke-hairline.pdf`, `crates/pdf2-render/tests/rendering_w12.rs`) |
| 2 curves | 8.5.2.2, 8.5.2.4 | a four-cubic circle covers πr² = 2827 px at 1 px/pt, within 4% |
| 3 images | 8.9.5.2 | a 2×2 checkerboard at 4× scale keeps exact 60 px block edges; `/Decode [1 0 …]` inverts; `/Indexed` picks palette entries; a quarter-turn matrix maps image space to device space without mirroring |
| 4 page box | 14.11.2 | a `/MediaBox` with a non-zero origin shifts content to the canvas corner |
| 5 rotate | 7.7.3.3 | `/Rotate 90` swaps the canvas dimensions and turns the page clockwise; `tests/fixtures/rotate-270.pdf` pins the other quarter turn on a shifted box, `(x, y) → (y1 − y, x1 − x)`, with no mirroring |
| 6 text | 9.3.3, 9.4.4 | `Tz 50` halves the run width; `Tw 40` on two spaces widens it by 80 units |

Every page also asserts `unsupported_total() == 0`, so a fixture cannot quietly
pass by being ignored.

## Regression net

`tests/fixtures/golden/calibration-*.png` pin every page, page 1–6, as the
renderer draws them today; `golden/paths.png` and `golden/images.png` do the
same for the older fixtures. They catch accidental changes, and the probes catch
wrong ones.

```sh
cargo run -p pdf2-render --bin pdf2-render-golden -- --fixture tests/fixtures/calibration.pdf --page 3 --out /tmp/p3.png
BLESS=1 cargo test -p pdf2-render --test calibration   # re-bless after an intended change
```

Re-blessing is a review event, not a repair: a golden that moves has to be
explained by a probe or by the clause it implements.

## Opt-in CMYK fallback and reviewed pixels (2026-12-26)

The non-default `icc-default-cmyk` feature applies the bundled perceptual CMYK profile only after explicit `/ICCBased`, `/DefaultCMYK` and catalog CMYK output intents. Default and existing `icc` output is unchanged. The profile is not a universal SWOP replacement. Direct `/DeviceCMYK cs` now transforms the specified initial `[0 0 0 1]` under this feature; previously the managed fallback incorrectly used zero ink.

The calibration page-1 golden was reviewed as a separate file, `tests/fixtures/golden/icc-default-cmyk/calibration-1.png`; the default `calibration-1.png` is untouched. Only three DeviceCMYK cell interiors change. Geometry, alpha, the rich-black cell and all other pixels are identical:

| Cell | Default RGBA | Managed RGBA | Changed pixels | Mean absolute channel delta | Max |
| --- | --- | --- | ---: | ---: | ---: |
| Cyan `(1,0,0,0)` | `[0,255,255,255]` | `[0,174,239,255]` | 1 600 | 32.333333 | 81 |
| Half K `(0,0,0,0.5)` | `[128,128,128,255]` | `[147,149,151,255]` | 1 600 | 21.000000 | 23 |
| Red `(0,1,1,0)` | `[255,0,0,255]` | `[237,28,36,255]` | 1 600 | 27.333333 | 36 |
| Rich black `(1,1,0,1)` | `[0,0,0,255]` | `[0,0,0,255]` | 0 | 0 | 0 |

Across the 200×200 page, **4 800 of 40 000 pixels** change and **35 200 are byte-identical**. Mean absolute channel delta over changed pixels is **26.888889**, maximum **81**. Default golden SHA-256 is `335fe043f59f84e4ccf484ae7bbee11ce8e3346cc1531f5e833af8df40a4ca99`; the reviewed managed golden is `24c2553143dbd1ddd6c28264e09cf080c4bce8e47245229aaad34e9c110616a2` (1 082 → 1 102 bytes). Each changed pixel is justified by the profile transform of its exact CMYK input, not by a geometry or masking change.

Other legacy expectations updated for the same opt-in transform, with original tolerances retained or tightened, are:

| Fixture/probe | Default | Managed |
| --- | --- | --- |
| DCT cyan / red / K-only black | `[0,255,255]` / `[255,0,0]` / `[0,0,0]` | `[0,174,239]` / `[237,28,36]` / `[35,31,32]` |
| YCCK green / blue | `[0,255,0]` / `[0,0,255]` | `[0,166,81]` / `[46,48,146]` |
| Direct DeviceCMYK initial / half ink | `[0,0,0]` / `[64,64,64]` | `[35,31,32]` / `[82,73,71]` |
| Separation midpoint / full ink | `[255,127,127]` / `[255,7,7]` | `[247,150,121]` / `[238,39,39]` |
| No-catalog-CMYK swatch | `[138,122,107]` | `[150,134,119]` |

Tests whose purpose is specifically naive arithmetic use an explicit naive `/DefaultCMYK` control when the new feature is enabled; the managed DCT tests separately compare fallback output with a real explicit ICC stream. Remaining boundaries are explicit: four-component soft-mask `/BC` is naive for lack of colour-space context; non-CMYK DCT/JPX conversion is unchanged; codestream-carried JPX ICC/unknown spaces are unsupported.

### Focused profile-identity regressions (2026-12-26)

Decoded-image caches now bypass explicit ICC spaces and default/output-profile contexts whose identity is absent from their keys. Stable naive images retain caching, and optional-content checks are unchanged. `icc_default_cache.rs` draws the same small DeviceCMYK XObject at the same target in both orders—page default A → Form bundled fallback and page fallback → Form default A—and checks explicit ICC A and explicit bundled controls.

Header-only enumerated-CMYK JPX resolves the selected default/catalog/bundled space after its component count is known; dictionary `/ColorSpace` retains highest priority. `icc_default_jpx.rs` covers DefaultCMYK, catalog output intent, default-over-catalog precedence, dictionary-over-default precedence, bundled-only fallback and an explicit naive-default control. Direct and resource-aliased DeviceCMYK initialisation shares one device-origin helper, so `icc_default_initial.rs` proves Table 74 K=1 for both fill and stroke against direct-name controls.

The mandated fixture dispatch generated `crates/pdf2-render/tests/fixtures/cmyk-header.jp2` twice with identical **234-byte** content, SHA-256 `1113de9d36cb59fc7b24380a9e2c46c9e4ac1a5bbfbe890e977220a312ecaad7`; `make_fixtures.py` remains at its frozen **2 767 lines**. Executed focused results: **3 new regressions**, **40 existing image/cache tests**, and **38 existing colour/ICC tests** passed. Focused default and `icc jpx` compatibility runs also passed **58** and **67 tests**. Modified-file rustfmt and Clippy for default, `icc`, and `icc-default-cmyk jpx` passed without warnings. No full gate or new oracle/wasm fidelity measurement was run.

## Oracles and tolerances

Hand-computable pages stop scaling once text layout, transparency and fonts are
involved. For those, the claim has to be measured against independent engines —
and the tolerance has to come from *their* disagreement rather than from a
number someone liked.

**[`docs/PROOF.md`](PROOF.md) is the proof strategy**: the three tiers of
evidence (arithmetic fixtures, a committed curated corpus, pinned upstream
corpora in CI), the licences behind each corpus, which engines are oracles
(poppler, mupdf, Ghostscript in the gate; pdfium, pdf.js and PDFBox as manual
cross-checks), the three metrics per page (geometry, text, pixels at 144 DPI),
and the rule that our tolerance is the largest inter-oracle spread on that page
plus 10% — with a 1% fallback bound where no calibration exists yet.

A golden PNG pins a regression; it never proves a new claim. A file outside its
tolerance is a finding in `docs/CORPUS.md`, not a re-blessing.

## What the calibration found

The fixture was written after the 1.0 release, and it immediately failed on four
real bugs:

1. **Every Bézier curve was drawn to its last control point.** `point_operand`
   treated a caller's point slot as a number index, so `c x1 y1 x2 y2 x3 y3`
   moved to `(x2, y2)`. Curves in 1.0.0 are visibly wrong; a semicircle fixture
   is now part of the coverage.
2. **`/Decode` was ignored**, so inverted and rescaled images rendered as raw
   samples.
3. **Joins were always round** — `j` was parsed and dropped, and the miter limit
   `M` was not read at all.
4. **`/Rotate` was ignored**, so a rotated page rendered unrotated on the media
   box canvas. The renderer now honours 90/180/270; `page-tree.pdf` page 2
   (which inherits `/Rotate 90`) exposed the change in the older golden test.

## Fonts

| What the PDF carries | What the renderer does |
| --- | --- |
| Simple font with `/FontFile2` (embedded TrueType) | glyph outlines from `skrifa`/`read-fonts`, placed by the PDF's encoding — proven by page 9, whose font this repository generates from the same 5×7 alphabet (`A` and `B` are letters with closed holes, so a probe can tell an outline from the fallback). Windows symbolic `(3,0)` subtables are consulted at `0xF000 \| code` and then at the bare code; descriptor `/Flags 4` gives the symbol map precedence, while non-symbolic fonts keep encoding/Unicode authority and retain Mac Roman and symbol fallbacks (`tests/fixtures/make_symbolic_truetype.py`, `crates/pdf2-render/tests/symbolic_truetype.rs`) |
| Simple font with `/Encoding` (`WinAnsiEncoding`, `/Differences`) | codes map through the encoding; `A` remapped to `/bullet` draws the bullet. `/Differences` glyph names resolve through the generated Adobe Glyph List table, so `/Lslash`, `/oe`, `/florin`, `/Euro`, `/minus`, the ligatures `/ff` `/ffi` `/ffl` `/st` `/longs` `/longst` and the rest draw and extract as their characters (`tests/fixtures/glyph-names.pdf`, `tests/rendering_w13_extraction.rs`, `tests/rendering_w17_extraction.rs`, `crates/pdf2-render/tests/rendering_w13.rs`) |
| Simple font with `/ToUnicode` (`9.10.3`) | the map replaces the encoding's characters for extraction and may map one code to several characters (`tests/fixtures/simple-tounicode.pdf`, `tests/rendering_w13_extraction.rs`) |
| `/Widths` and the descriptor's `/MissingWidth` | used for advances, so spacing matches the file instead of a fixed 0.6 em |
| Base-14 with no program (Helvetica and friends) | the bundled metric-compatible **Pdf2Sans / Pdf2Serif / Pdf2Mono** outlines (subsetted Liberation 2.1.5 under OFL-1.1), selected by the standard-14 name; `/Widths` still drives placement. `Symbol` and `ZapfDingbats` remain on the bitmap fallback and report `font:base14-symbol` |
| A real book page | `book.pdf` — six paragraphs of public-domain prose set in an embedded Crimson Text subset, typeset by the fixture generator from the font's own advances, with `text()` extraction asserted on the result |
| `/Type0` + `/Identity-H` + `CIDFontType2` with `/FontFile2` | two-byte codes, `/CIDToGIDMap` (identity or stream) to glyph ids, `/W`/`/DW` advances — proven by pages 10 and 11, where the same codes draw different glyphs once the map is swapped |
| `/ExtGState` (`8.4.5`): `/ca`, `/CA`, `/BM` (all sixteen), `/LW`, `/LC`, `/LJ`, `/ML`, `/D`, `/RI`, `/FL`, `/SMask` (`/Luminosity` and `/Alpha`), `/Font` | **honoured**, and carried by `q`/`Q`; parameter values may be indirect objects (`tests/fixtures/extgstate-indirect.pdf`, `crates/pdf2-render/tests/rendering_w17.rs`). Flatness (`i` and `/FL`) is a device-pixel tolerance: 0 keeps the fixed 24-step cubic subdivision, a positive value subdivides each curve only to that error (`tests/fixtures/flatness.pdf`, `crates/pdf2-render/tests/rendering_w13.rs`). A `/BM` array uses its first recognized blend mode (`tests/fixtures/extgstate-bm-array.pdf`, `crates/pdf2-render/tests/rendering_gaps_w9.rs`). A luminosity soft mask is rendered from its `/G` onto its `/BC` backdrop (black when absent) and multiplied into the coverage mask; an alpha soft mask renders its `/G` onto a transparent canvas and multiplies the accumulated alpha; a `/TR` transfer function is applied to either mask's byte values, and `/SMask /None` is not a mask. The mask group's form `/Matrix` is concatenated with the CTM at `gs` and its `/BBox` clips it (`tests/fixtures/soft-mask-transform.pdf`); an image's `/SMask` `/Matte` is inverted before conversion (`tests/fixtures/image-matte.pdf`). `/Font [font size]` selects the font and size the way `Tf` does. The sixteen blend modes follow the CSS formulae the standard refers to, `(1-a)·Cb + a·B(Cb, Cs)` over an opaque backdrop; over a transparent group backdrop the source shows through (11.3.3), pinned by `tests/fixtures/group-blend.pdf` (`crates/pdf2-render/tests/rendering_gaps.rs`). The rendering intent (`ri` and `/RI`) selects the transform an `/ICCBased` colour converts through (8.6.5.8), carried by `q`/`Q` (`tests/fixtures/icc-intent.pdf`, `crates/pdf2-render/tests/icc_intent.rs`) |
| `sh`: shadings types 1–7 | **drawn**. Types 1 (function), 2 (axial) and 3 (radial) sample per pixel inside the current clip with the fill alpha and blend mode; colour spaces `DeviceGray`, `DeviceRGB`, `DeviceCMYK`. Radial `/Domain` maps the blend parameter into the function argument and two zero-radius circles paint nothing (`tests/fixtures/radial-domain.pdf`). `/BBox` clips the painted region in shading space; `/Background` fills the parts of a shading-pattern fill outside the shading's bounds, while `sh` ignores it (Table 78 NOTE). Mesh shadings (types 4–7: triangle mesh, lattice, Coons and tensor patches) are decoded by `crates/pdf2-render/src/mesh.rs` and painted by triangles, Gouraud-blended and bounded by `MAX_TRIANGLES`; a malformed mesh keeps the `sh` report (`tests/mesh_shading.rs`) |
| `cs`/`CS`, `sc`/`SC`, `scn`/`SCN` (`8.6.8`, `8.6.5.6`) | **honoured**, with independent nonstroking and stroking state: direct `/DeviceGray`/`/DeviceRGB`/`/DeviceCMYK`/`/Pattern` operands work without a resource entry and `cs`/`CS` initialize the colour per Table 74 (`tests/fixtures/colour-operator-space.pdf`, `crates/pdf2-render/tests/rendering_w12.rs`), and `/DefaultGray`/`/DefaultRGB`/`/DefaultCMYK` remap device spaces in content, images, shadings and inline images (`tests/fixtures/default-device-spaces.pdf`); both current colour spaces start as DeviceGray so `sc`/`SC`/`scn`/`SCN` work before any `cs`/`CS` (`tests/fixtures/default-colour-space.pdf`, `crates/pdf2-render/tests/rendering_w11.rs`); `cs`/`CS` select different colour spaces, `sc`/`SC`/`scn`/`SCN` convert through their own space, a pattern may paint a stroke as well as a fill, a solid colour operator clears the pattern it replaces, and `B`/`b` paint a fill pattern and a stroke pattern together. Covers tint spaces (`/Separation`, `/DeviceN`), `/Indexed` colour tables in content and shadings (`tests/fixtures/indexed-colour.pdf`), `/CalGray`/`/CalRGB`/`/Lab`/`/ICCBased`, shading patterns (`/PatternType 2`) and tiling cells (`/PatternType 1`); proved by `crates/pdf2-render/tests/colour_spaces.rs`, `rendering_w11.rs` and `rendering_w12.rs`; direct device and `Pattern` names, Table 74 initial colours and `/DefaultGray`/`/DefaultRGB`/`/DefaultCMYK` remapping (`8.6.5.6`) are pinned by `tests/fixtures/colour-operator-space.pdf` and `default-device-spaces.pdf`; the current rendering intent (`ri`, `/RI`) selects the transform an `/ICCBased` space converts through (8.6.5.8), pinned by `tests/fixtures/icc-intent.pdf` and `crates/pdf2-render/tests/icc_intent.rs` |
| `BX`/`EX` compatibility sections (`7.8.2`) | **honoured**: operators this renderer does not recognise inside a compatibility section are ignored and not reported, while the same operator outside one is named in the page report (`tests/fixtures/compat-section.pdf`, `crates/pdf2-render/tests/rendering_w11.rs`) |
| `/PatternType 1` tiling patterns (`8.7.3`, Table 73) | **drawn**: the cell's `/BBox` clips each copy, `/XStep`/`/YStep` are the lattice (a zero step is reported, not divided) and a negative step indexes the same lattice by its magnitude (`tests/fixtures/tiling-negative.pdf`, `crates/pdf2-render/tests/rendering_w10.rs`), `/PaintType 1` paints the cell's own content and `/PaintType 2` is a stencil poured with the colour `scn` gave (`[/Pattern /DeviceRGB]` names the space), and `MAX_TILE_CELLS` bounds a lattice the clause leaves unbounded. The cell runs with the **parent stream's initial state** and its own `/Resources` |
| `/Separation` and `/DeviceN` colour spaces (`8.6.6.4`, `8.6.6.5`) | **read** wherever a shading, an image (including inline images), or the content stream's `cs`/`CS`/`sc`/`SC`/`scn`/`SCN` names one: the tint runs through the space's own `/Function` into the alternate space, independently for fill and stroke (`tests/fixtures/colour-spaces.pdf`, `crates/pdf2-render/tests/colour_spaces.rs`) |
| `/CalGray`, `/CalRGB` and `/Lab` colour spaces (`8.6.5.3`–`8.6.5.5`) | **drawn** from their dictionary forms in content streams, images and shadings: gamma, white point, matrix and `/Range` are read and the result converted through CIE XYZ to sRGB (`crates/pdf2-render/src/cie.rs`); `tests/fixtures/colour-spaces.pdf` pins the arithmetic (`crates/pdf2-render/tests/colour_spaces.rs`), and `/Lab` images use Table 90's default `/Decode [0 100 amin amax bmin bmax]` (`tests/fixtures/lab-image.pdf`, `crates/pdf2-render/tests/rendering_w10.rs`) |
| Colour-key `/Mask` (`8.9.6.4`) | **tested** on the raw samples before `/Decode` at every legal depth: 1/2/4-bit key values are scaled to the widened bytes and 16-bit images compare big-endian 16-bit samples (`crates/pdf2-render/src/image.rs`, `tests/fixtures/colour-spaces.pdf`, `crates/pdf2-render/tests/colour_spaces.rs`, `crates/pdf2-render/tests/sixteen_bit.rs`) |
| Image `/SMask` (`8.9.5.3`, Table 143) | **drawn** with its own resolution unless `/Matte` requires matching dimensions: the mask is decoded at the parent's target grid when large enough and sampled across the unit square when smaller (`tests/fixtures/smask-independent.pdf`, `crates/pdf2-render/tests/rendering_gaps_w9.rs`) |
| `/Function` objects (`7.10`, types 0, 2, 3, 4) | **read and painted**: `function.rs` parses and evaluates them, type 4 through a bounded PostScript-calculator stack machine; sampled tables read 1, 2, 4, 8, 12, 16, 24 and 32-bit `/BitsPerSample` values and drive shadings and tint transforms (`tests/fixtures/rendering-completeness.pdf`, `crates/pdf2-render/tests/rendering_completeness.rs`) |
| `/CCITTFaxDecode` images, one-dimensional (`/K` 0) | **drawn**: `src/fax.rs` decodes the run-length lines into one-bit rows, honouring `/Columns`, `/Rows`, `/EndOfLine`, `/EncodedByteAlign`, `/EndOfBlock` and `/BlackIs1`, and the image path widens 1-bit samples |
| `/CCITTFaxDecode` images, two-dimensional (`/K` > 0, `/K` −1) | **drawn**: T.4 §4.2.1.2's changing-element model — the coding line is a list of change positions whose parity is the run's colour, `b1`/`b2` are tracked on the reference line as `a0` advances, and the modes are pass, horizontal and vertical ±3, with a backward vertical walking the list back. G4 codes every line this way; G3 mixed mode reads the tag bit after an EOL, and the EOL is looked for even when `/EndOfLine` is absent because writers emit it anyway. `ccitt_EndOfBlock_false.pdf` draws all six of its images (`/K` −1, 0, 1, both `/EndOfBlock` values) and reports every operator supported; the fax decoder also runs as the terminal stage of a filter chain after byte filters such as `/ASCIIHexDecode` (`tests/fixtures/fax-chained.pdf`, `tests/filters_w17.rs`) |
| `/DCTDecode` (JPEG) images, 1- and 3-component | **drawn** through `jpeg-decoder` (the `dct` feature, on by default); the decoder can scale to 1/2, 1/4 or 1/8 during decoding, so an oversized scan drawn small is charged for the grid a page can show rather than its full raster. The JPEG header's actual output size is checked against the decode budget before the pixels are built. Image-level `/SMask` and `/Mask` stencil streams are applied to the decoded grid, like the non-DCT image path; an `/SMask` `/Matte` is un-blended before colour conversion (`tests/fixtures/dct-matte.pdf`, `crates/pdf2-render/tests/rendering_w17.rs`), and the colour-key `/Mask` array is tested on the JPEG samples before `/Decode` (`tests/dct.rs#a_dct_image_soft_mask_hides_black_samples`) |
| `/DCTDecode` CMYK images (4 components) | **drawn**: plain CMYK and YCCK (Adobe APP14 transform 2) are both converted, the Adobe APP14 inversion PDF 7.4.8 describes is undone — unless the writer stated it as `/Decode`, which is the same statement — and the samples become RGB by the multiplicative rule. `cmykjpeg.pdf`'s photograph draws, and `tests/fixtures/cmyk-jpeg.pdf` pins four quadrants (white, cyan, red, black) to ±8 of the ink arithmetic; `tests/fixtures/ycck-jpeg.pdf` pins the YCCK quadrants. A YCCK image with an `/SMask` `/Matte` is un-blended in CMYK before conversion (`tests/fixtures/ycck-matte.pdf`, `crates/pdf2-render/tests/rendering_w17.rs`) |
| `/JPXDecode` (JPEG 2000, `7.4.9`) | **drawn** behind the `jpx` feature (off by default — ~77 KiB gzip, ADR 0007): the codestream decides the width, height, colour space and depth, because `/ColorSpace` may be absent and `/BitsPerComponent` is ignored, and its header is checked against the decode budget **before** the pixels are decoded. Grey, RGB and CMYK map onto the renderer's own spaces; `/DecodeParms /SMaskInData` 1 uses an alpha channel as the image soft mask and 2 un-premultiplies it first (`tests/fixtures/jpx-alpha.pdf`, `crates/pdf2-render/tests/rendering_w14.rs`); an alpha channel without it, an `Icc` space and an unnamed one are refused by name. `bug_jpx.pdf` draws |
| `/JBIG2Decode` (`7.4.7`) | **drawn** behind the `jbig2` feature (~63 KiB gzip): `/DecodeParms /JBIG2Globals` names a separate stream whose segments are decoded first, the page information gives the size (checked against the budget), and the sink writes 1-bit rows with **1 for white** the way the clause and the CCITT writer do. The two pdf.js pages draw identical rasters, and both are gated by the oracle at **0.243040 mean against an engines' spread of 0.326558** (4×4) — closer to the engines than they are to each other. A row-stride defect in this renderer's sink put them 31.261 away until it was found against pdfium's reference raster (`docs/RENDERING-QUALITY.md`) |
| Inline images (`8.9.7`: `BI` … `ID` … `EI`) | **drawn**: the abridged dictionary between `BI` and `ID` is parsed with Table 93/94 abbreviations (`W`/`H`/`BPC`/`CS`/`F`/`D`/`DP`/`IM`/`I`) and full names; a `/ColorSpace` name that is not a device abbreviation is resolved through the current `/Resources /ColorSpace` dictionary (`tests/fixtures/inline-resource-colour.pdf`, `crates/pdf2-render/tests/rendering_w11.rs`); the single delimiter after `ID` starts the payload, and the image runs through the same decoder and paint path as an `/Image` XObject (DeviceGray/RGB/CMYK/Indexed, 1–16 bits, `/Decode`, `/ImageMask`, `/Mask`, `/Interpolate`, CTM, alpha and blend). Unfiltered payloads use the declared width × height × components length, so `EI`-like bytes inside the samples do not end the image; ASCIIHex/ASCII85/RunLength terminate structurally; Flate/LZW/DCT/JPX/JBIG2 are located by a bounded whole-operator `EI` scan with decompression, JPEG EOI, JPX EOC or exact JBIG2 segment validation. Filter chains of Flate/LZW/ASCIIHex/ASCII85/RunLength, a terminal DCT, JPX (`jpx` feature) or JBIG2 (`jbig2` feature), and lone CCITT are supported; inline JPX/JBIG2 match their XObject render even with `EI`-like bytes inside the payload (`bug_jpx.pdf`, `bitmap-composite-and-xnor.pdf` in `crates/pdf2-render/tests/inline_images.rs`), while feature-off JPX/JBIG2 and unknown filters report `BI:filter` without failing the page. A malformed dictionary or missing `EI` is still an error; malformed/truncated JPX/JBIG2 payloads are refused as `BI`; inline images cannot carry indirect references, so `/SMask` and stream `/Mask` are unavailable (`crates/pdf2-render/tests/inline_images.rs`) |
| Scan conversion (`10.7`) | **anti-aliased**: four sub-scanlines per row with exact horizontal coverage, summed and blended once per pixel; the vertical error is the only one left, and `corpus/aa-ceilings.tsv` gates it at 1×1 |
| Annotation appearance streams (`12.5.5`) | **drawn**: `/Annots → /AP → /N`, placed by mapping the appearance's transformed `/BBox` onto the annotation's `/Rect`, after the page content; `/AS` selects from a state dictionary and an `/AS` naming no state draws nothing, `/F` invisible/hidden/no-view annotations are skipped, and an annotation `/OC` that is hidden under the document's default optional-content configuration is skipped (`tests/fixtures/annotation-missing-state.pdf`, `crates/pdf2-render/tests/rendering_gaps_w9.rs`, `crates/pdf2-render/tests/optional_content.rs`). An annotation's `/CA` constant opacity and `/BM` blend mode apply to its whole appearance through an offscreen buffer, a `/BM` array using its first recognized mode (`11.6.3`, `tests/fixtures/annotation-bm-array.pdf`) (`tests/fixtures/colour-spaces.pdf`, `crates/pdf2-render/tests/colour_spaces.rs`). `/Square`, `/Circle`, `/Line`, `/Polygon`, `/PolyLine` (plus the writer's `/Polyline` spelling), `/Ink`, `/Highlight`, `/Underline`, `/StrikeOut`, `/Squiggly`, `/Text`, `/FileAttachment` and `/Caret` annotations without a usable `/N` synthesize a local Form XObject from `/C`, `/IC`, `/BS`/`/Border`, `/L`, `/Vertices`, `/InkList`, `/QuadPoints` and `/Rect`. Square/Circle support interior fills, rounded Square corners, solid/dashed borders and deterministic double-stroke `/B`/`/I` edges; markup follows each quad and Highlight uses 0.35 constant alpha. Explicit `/AP /N` streams retain precedence; explicit state dictionaries, including an empty one or an `/AS` miss, draw nothing rather than synthesize; missing or unusable `/N` permits synthesis, and visibility handling is unchanged. `/Link`, `/Popup`, `/Widget`, `/FreeText`, `/Stamp` and `/Redact` remain unpainted without an appearance. Generated coverage is defined in `tests/fixtures/make_annotation_defaults.py` / `tests/fixtures/annotation-defaults.pdf` and `crates/pdf2-render/tests/annotation_defaults.rs`. Authored markup, note, free-text and shape annotations generate the same kind of `/AP /N` Form XObject (free-text appearance lines split on `\r`, `\n` and `\r\n`), and flattening appends that placement as page content for pixel-identical output (`crates/pdf2-render/tests/annotation_authoring.rs`), skipping annotations whose `/OC` is hidden like rendering does (`crates/pdf2-render/tests/annotation_flatten_oc.rs`); filled text and choice fields generate `/AP /N` appearances with `/DA` or a Helvetica 12 fallback, `/MK` background/border and multi-select display lines (`tests/form_choice_fill.rs`, `crates/pdf2-render/tests/form_appearances.rs`) |
| Optional content (`8.11`) | **drawn** (default `/D` configuration and explicit overrides): `Document::optional_content` reads the catalog's `/OCProperties` `/OCGs` and the `/D` default configuration (`/BaseState`, `/ON`, `/OFF`, `/AS`→named `/Configs`); the renderer gates marked-content `/OC` (inline property list, `/Resources /Properties` name, `/OC` inside a property dictionary, direct OCG or `/OCMD` dictionary, array, or indirect reference) and `/OC` on Form/image XObjects and annotation dictionaries (`12.5.2`). An `/OCMD` evaluates its `/VE` visibility expression (`And`/`Or`/`Not`, taking precedence over `/OCGs`/`/P`) and accepts a single group dictionary as well as an array (`tests/fixtures/oc-ve.pdf`, `crates/pdf2-render/tests/rendering_gaps.rs`). `/Usage /View /ViewState /OFF` hides a group, direct OCG or OCMD dictionary in viewing applications even when `/D /ON` lists it (`tests/fixtures/oc-usage.pdf`, `crates/pdf2-render/tests/rendering_w14.rs`). Hidden content is skipped past its matching `EMC` (nested `BDC`/`EMC`, `Artifact`, `ActualText` and `q`/`Q` stay balanced) and missing references stay visible. `OptionalContentOverride` (`show_group`/`hide_group` by object id, `show_name`/`hide_name` by `/Name`, later rules winning) drives `render_page_with_override`/`render_page_number_with_override`; unspecified groups keep `/D`, and the effective group states feed marked content, `/OC` arrays, `/OCMD` membership policies, direct OCG dictionaries and XObject/annotation `/OC` alike. Existing entry points are unchanged. `tests/fixtures/layers.pdf`, `tests/fixtures/optional-content.pdf`, `crates/pdf2-render/tests/optional_content.rs`, `crates/pdf2-render/tests/optional_content_override.rs` and `golden.rs`. The wasm bindings expose the groups and `/D` metadata through `layers()`/`layerConfiguration()` and per-call overrides through `renderPageWithLayers`/`renderPageToCanvasWithLayers` (cached image reuse), with ordered `{name | id, visible}` rules validated before rendering (`crates/pdf2-wasm/README.md`, `check-layers.mjs`); the demo lists the active document's groups as checkboxes and repaints the page, thumbnails and continuous view on a toggle (`demo-test-layers.mjs`) |
| `/Subtype /Form` XObjects (`8.10`) | **drawn**: the form's `/Matrix` is concatenated, its `/BBox` clips, its `/Resources` replace (or inherit) the current ones, and nesting is capped at `MAX_FORM_DEPTH` (8) with the excess reported as `Do` |
| `/Type0` with an embedded `/Encoding` CMap stream + `CIDFontType2`/`CIDFontType0` program | **drawn**: the stream is parsed by `pdf2::EncodingCMap` (`src/cmap_encoding.rs`), codes are split by the CMap code space (longest matching width) and mapped to CIDs for `/W` advances and `/CIDToGIDMap` glyph ids; `/WMode 1` in the CMap or descendant advances vertically by `/W2`/`/DW2` (default `[880 -1000]`, `tests/fixtures/vertical-w2.pdf`), and `Tw` applies to a single-byte code 32 but never to 32 inside a multi-byte code (`tests/fixtures/composite-word-spacing.pdf`, `crates/pdf2-render/tests/rendering_w10.rs`) |
| `/Type0` without a usable program or with an unshipped CMap name | **not drawn**, reported by reason: `font:Type0-no-program`, `font:Type0-cmap`, `font:CIDFontType0-unknown`. The renderer maps all **47 vendored Adobe predefined CMaps** through CIDs: Japan1 names unconditionally, GB1 through `gbk-core`/`gbk`, CNS1 through `cns`, and Korea1 through `korean`, including supported `-V` aliases and inherited `usecmap` bases. The 43 affected vertical aliases check Adobe's V CID overrides before falling back to H; `CNS2-V` remains identical to H and `CNS-EUC-V` keeps its standalone full V table (`tests/cmap_vertical_cids.rs`, `crates/pdf2-render/tests/cid_cmap_vertical.rs`). Unknown names remain reported `font:Type0-cmap` |
| `/FontFile3` CFF and OpenType programs on a `/Type0` font | **drawn**: the bare CFF is wrapped in the smallest OpenType container and its charset is inverted so a CID finds its glyph (`docs/adr/0010-maintained-font-backend.md`); the CFF Top DICT `/FontMatrix` scales outline coordinates, so a 2048-unit subset is not drawn 2.048× oversized. An OpenType program with TrueType outlines (`0x00010000`/`true`) is read through the TrueType path, including `/FontFile3` on a `CIDFontType2` (`tests/fixtures/opentype-truetype.pdf`, `crates/pdf2-render/tests/rendering_w14.rs`) |
| A TrueType program with no `cmap` table or only an unconsultable `(3,2)` map | **not drawn**, reported: `font:TrueType-without-cmap`. The codes cannot be decoded without a usable map, and guessing glyph ids draws wrong glyphs (`docs/RENDERING-QUALITY.md`) |
| A page that paints and produces an empty raster | reported: `drew-nothing`, so a blank page that should have had content is visible instead of silent |
| simple-font `/FontFile3` CFF programs | **drawn**: a bare CFF has no `cmap`, so the charset's glyph **names** are the route — each name is read back to a character and a code finds its glyph through the encoding; the Top DICT `/FontMatrix` scales outlines (a 2048-unit `Type1C` subset draws at its true size). A `/Subtype /OpenType` program with TrueType outlines is dispatched to the TrueType reader instead of being refused (`tests/fixtures/opentype-truetype.pdf`, `crates/pdf2-render/tests/rendering_w14.rs`). `ShowText-ShadingPattern.pdf` stopped reporting `font:FontFile3` and set its text in the embedded Arial subset |
| Type 3 fonts (`9.6.5`): `/CharProcs`, `/Encoding` `/Differences`, `/FontMatrix` | **drawn**: each glyph's content stream runs in glyph space — the font matrix first, then the text rendering matrix — with the font's own `/Resources`, `d0`/`d1` read for the width the `/Widths` array supplies, and the recursion limited by the same depth cap as a form. `/FontMatrix` scales `/Widths` into text space for both advances and extraction (`tests/fixtures/type3-font-matrix.pdf`, `crates/pdf2-render/tests/rendering_w13.rs`, `tests/rendering_w13_extraction.rs`). `Type3WordSpacing.pdf` and `ContentStreamCycleType3insideType3.pdf` draw, both reporting every operator supported; a named base encoding (`/WinAnsiEncoding`) matches its character names against `/CharProcs` (`tests/fixtures/type3-base-encoding.pdf`, `crates/pdf2-render/tests/rendering_w12.rs`) |
| `/FontFile` (Type 1) programs | **drawn**: `crates/pdf2-render/src/type1.rs` reads the program in PFA or PFB form, decrypts the `eexec` section with the format's fixed key (`R = 55665`, and `4330` for the charstrings unless `/lenIV` is `-1`), reads `/Subrs`, `/CharStrings` and the program's `/FontMatrix` from the binary-token form, and interprets the drawing operators — `hsbw`, `sbw`, `rmoveto`, `hmoveto`, `vmoveto`, `rlineto`, `hlineto`, `vlineto`, `rrcurveto`, `closepath`, `callsubr`, `callgsubr`, `return`, `endchar`, `div`, the flex group — with hints popped and ignored. `seac` composes a StandardEncoding base and accent glyph, shifting the accent by `adx`/`ady` in glyph space through `/FontMatrix` (`tests/fixtures/type1-seac.pdf`, `crates/pdf2-render/tests/rendering_w14.rs`; `crates/pdf2-render/src/type1_crypt.rs` holds the table), and `callothersubr` interprets the flex helper. `tests/fixtures/type1.pdf` is a generated font (three glyphs, one through `callsubr`) and `crates/pdf2-render/tests/type1.rs` checks three ink bands. It cannot join the oracle list yet: FreeType rejects the generated program ("Couldn't create a font for 'Fixture'"), so the engines substitute a font and a comparison would measure the substitution |
| `Tr` text rendering modes 0–7 (`9.3.6`, Table 104) and the clipping half of 4–7 | **drawn**: outline fonts use 0 fill, 1 stroke, 2 both, 3 nothing, 4 fill+clip, 5 stroke+clip, 6 both+clip and 7 clip only; their polygons join the current clip under the non-zero winding rule, accumulate glyph by glyph and are restored by `q`/`Q`. ISO 32000-2 §9.3.6 gives **Type 3** fonts an explicit exception: modes 3 and 7 render nothing, modes 0–2 and 4–6 run the glyph description as authored, and modes 4–7 add nothing to the clipping path (`tests/fixtures/tr-clip-type3.pdf`, `crates/pdf2-render/tests/tr_clip_type3.rs`) |
| Pattern-painted outline text (`/PatternType 1` and `2`) | **drawn** for fill, stroke and fill+stroke text modes. Glyph coverage uses the same four sub-scanlines and exact horizontal fractions as solid text; pattern coordinates use the content `state.ctm`, not the glyph text matrix. A `/Pattern` space with no named pattern paints nothing. Disjoint glyphs in opaque single-paint runs share tiling work; possible overlaps flush in original paint order, while fill+stroke and clipping modes stay per glyph under the render-wide cell budget. Constant axial patterns without `/BBox` or `/Background` use the solid edge-cache route. Type 3 char procedures keep their inherited paint and glyph-space CTM. Regression coverage is defined by `tests/fixtures/make_pattern_text.py` / `tests/fixtures/pattern-text.pdf` and `crates/pdf2-render/tests/pattern_text.rs`. Smooth shading text remains reported as `text-shading` |
| Vertical writing mode | **drawn**: a `/WMode 1` composite font advances the pen down the page by each glyph's `/W2`/`/DW2` displacement (spec default `[880 -1000]`) rather than by `/W`, with hostile `/W2` ranges kept compact (`crates/pdf2-render/src/cid.rs`, `tests/fixtures/vertical-w2.pdf`, `crates/pdf2-render/tests/rendering_w10.rs`, `crates/pdf2-render/tests/vertical_writing.rs`). Literal predefined-V CIDs, CID-to-GID maps and `/W2`/`/DW2` advances are pinned by `crates/pdf2-render/tests/cid_cmap_vertical.rs` |

The report is the honest part: a page that used a font this renderer cannot draw
says so, rather than looking like a page of boxes with no explanation.

## The built-in text fallback

The Helvetica, Times and Courier standard-14 families without an embedded
program are drawn from bundled metric-compatible outlines: 12 subsetted faces
generated from Liberation 2.1.5 and renamed `Pdf2Sans`, `Pdf2Serif` and
`Pdf2Mono` under SIL OFL 1.1 (`crates/pdf2-render/src/data/liberation/`, notice
in `THIRD-PARTY-NOTICES.md`). The program supplies shapes only; `/Widths` and
the descriptor's `/MissingWidth` still drive advances, and a font with no
`/Widths` uses the face's own advances.

The 5×7 bitmap alphabet remains the honest fallback for anything without a
bundled face: `Symbol` and `ZapfDingbats` (reported as `font:base14-symbol`),
unknown base font names, and characters outside the subset's Latin/WinAnsi
range. ASCII letters, digits and punctuation draw; Latin-1 accents compose onto
their base letter; anything outside that set is a `.notdef` box, which is the
standard way to say "this glyph is not here".

## Transparency groups

A `BDC`/`BMC` … `EMC` group is drawn into an offscreen buffer that keeps its own
per-pixel alpha and composited onto the page by source-over (`11.6.6`); a group
nested inside another composites into its parent's buffer. The group's
transparency is what its shapes painted — not a `/Group` `/ca`, which is not the
group's opacity. A Form XObject carrying `/Group << /S /Transparency /I true >>`
is likewise drawn into a transparent buffer with initial blend Normal and alpha
1, then composited with the parent's blend, alpha, soft mask and `/BBox` clip
(`tests/fixtures/form-group.pdf`); an `/I false` form draws directly onto the
backdrop. Within any group buffer a blend mode over a transparent backdrop keeps
the source colour rather than blending with black (`tests/fixtures/group-blend.pdf`,
`11.3.3`). Three flags need no branch, each verified against poppler: isolation
(`/I`) on marked-content groups, because pouring the buffer onto the page is
what an isolated group does and poppler renders an isolated and a non-isolated
group identically; a group's `/CS`, because an RGB group already blends in RGB;
and knockout (`/K`), because poppler renders a `/K true` group source-over,
identically to `/K false`, even with a translucent shape. The `gs` dictionary's
soft masks, alpha constants, line parameters and sixteen blend modes are
honoured, one shape at a time.

## Image interpolation

`RenderOptions` is unchanged. Existing render entry points keep their current
nearest/bilinear behavior; four additive entry points select the image policy
explicitly without breaking exhaustive struct literals:

```rust
pub fn render_page_with_interpolation(
    document: &Document,
    page: &Page,
    options: &RenderOptions,
    interpolation: ImageInterpolation,
) -> crate::Result<RenderedPage>;

pub fn render_page_cached_with_interpolation(
    document: &Document,
    page: &Page,
    options: &RenderOptions,
    cache: &SharedImageCache,
    interpolation: ImageInterpolation,
) -> crate::Result<RenderedPage>;

pub fn render_page_number_with_interpolation(
    document: &Document,
    page_index: usize,
    options: &RenderOptions,
    interpolation: ImageInterpolation,
) -> crate::Result<RenderedPage>;

pub fn render_page_number_cached_with_interpolation(
    document: &Document,
    page_index: usize,
    options: &RenderOptions,
    cache: &SharedImageCache,
    interpolation: ImageInterpolation,
) -> crate::Result<RenderedPage>;
```

`ImageInterpolation::Bicubic` is opt-in and uses a separable four-tap
Catmull-Rom kernel (`a = -0.5`) only when a `/Interpolate true` image is
magnified on both axes relative to its **native** dimensions. Selection
therefore does not depend on which cache tier an earlier render held. The held
pixels can still differ by cache history because their grids differ. Streaming
`/Interpolate false` images stay nearest; a mismatched cached grid may blend
even when `/Interpolate` is false, which is existing cache behavior, not a
bicubic override. Minification keeps its existing path. A colour key (`/Mask`)
or soft mask (`/SMask`) is a per-source-sample property, so it is tested at the
nearest sample while the colour is filtered: a masked sample is skipped (the
backdrop shows through) and a soft-mask sample multiplies the coverage. The
axis-aligned fast path stays for opaque, unmasked images and caches horizontally
interpolated source rows between output rows; rotated, sheared, clipped and
masked images use the generic sampler.

Catmull-Rom has negative lobes and can ring. The raw 4×1 step at 40 destination
positions reaches **−18.8540625** and **273.8540625** (continuous kernel extrema
approximately **−18.8888889** and **273.8888889**). Before byte conversion the
paint path bounds the reconstructed sample to **[−8, 263]**, meeting the proposed
8-level ringing bound; the unit test pins both the raw extrema and the bounded
range. Final bytes clamp to 0…255. Bicubic remains slower than bilinear on the
measured magnified cases and grows artifacts; exact numbers are in
`docs/PERFORMANCE.md`, not presented as a performance win.

## Repeated renders

`render_page` decodes a page and throws it away, which is right for a batch
renderer and wrong for a viewer: the wasm demo re-renders on every zoom and
scroll, and a scanned page's cost is inflating its images. `render_page_number_cached`
takes an `ImageCache` for exactly that case, and images whose long edge is over
`IMAGE_CACHE_MIN_DIM` (1 024) device pixels keep the grid they were decoded to.
Everything else keeps the streaming path, which is why every committed golden
image is unchanged.

The grid is a *tier*, not a fixed resolution, and every decode looks one step
above the box it is for. A miss decodes the device box the page is being drawn
at times `CACHE_TIER_AHEAD` (1.5), so the first zoom step reads the grid rather
than inflating the image again; `CACHE_TIER_HYSTERESIS` (1.5) is how far a
render may magnify the held grid before it is replaced. Together they mean a
viewer ladder — the demo's is 1.25, 1.333 and 1.5 between neighbours — walks up
to 2.25 × of the box that caused a decode without another one, and zooming out
never decodes at all. That is what makes the demo's zoom feel instant on a
scanned page; a zoom from fit to 300 % decodes once, at the first paint, and
reads the held grid at 150 %, 200 % and 300 %. The ladder ends at the image's
own resolution or at `IMAGE_CACHE_MAX_DIM` (2 048), whichever comes first, so a
5 360-pixel scan renders at fit from a 1 125-pixel grid instead of a 30 MB one,
however far it is zoomed.

Two consequences are worth stating. A render reusing a grid reads it at a
different scale, so nearest sampling would alias what the box-filtered decode
did not and the neighbourhood is blended instead — which means the cached paint
of a first render is the same picture as the uncached one, not the same bytes;
`tests/cache.rs` holds it to under 4 levels per channel on the fixture. And the
cache is bounded by `IMAGE_CACHE_BUDGET_BYTES` (48 MiB), evicting the least
recently used image when a page pushes it over.

## Rendering a page region

`RenderOptions` is unchanged. Two additive entry points crop the raster to an
explicit rectangle in **device pixels** of the full-page image at the same
`scale` (after `/CropBox`, `/Rotate` and `/UserUnit`):

```rust
pub struct RenderRegion { pub x0: u32, pub y0: u32, pub x1: u32, pub y1: u32 }
pub fn render_page_region(
    document: &Document,
    page: &Page,
    options: &RenderOptions,
    region: RenderRegion,
) -> crate::Result<RenderedPage>;
pub fn render_page_number_region(
    document: &Document,
    page_index: usize,
    options: &RenderOptions,
    region: RenderRegion,
) -> crate::Result<RenderedPage>;
```

The rectangle is half-open, `[x0, x1) × [y0, y1)`, with the origin at the
top-left pixel of the full-page raster (`x` right, `y` down); the returned
canvas is `(x1 - x0) × (y1 - y0)` and its `(0, 0)` is the full raster's
`(x0, y0)`. The renderer shifts the page transform by that integer origin, so
every pixel matches the corresponding pixel of `render_page` with the same
scale, background, crop box and rotation, while only the region's canvas is
allocated. A region that is empty (`x0 >= x1` or `y0 >= y1`) or reaches outside
the full-page raster is refused with `Error::Malformed`; a whole-page region is
equivalent to `render_page`. The proof is `crates/pdf2-render/tests/region.rs`,
covering scale, background, rotation and crop box by pixel comparison.

The CLI exposes the same rectangle as `pdf2 render --region x0,y0,x1,y1`, in
whole non-negative device pixels of the full-page raster at `--scale`; the
command line refuses non-finite, non-integer and empty rectangles with exit
code 1, and the page refuses out-of-bounds rectangles with exit code 2.
`--json` reports `file`, `page`, `scale`, `width`, `height`, `out`, `region`
(`[x0, y0, x1, y1]` or `null`) and `report`; the PNG itself is deterministic
because both entry points end in the same fixed encoder. Tests live in
`crates/pdf2-cli/tests/render_region.rs`.

## Traced glyph output

`render_page_traced` and the wasm `glyphs`/`glyph_texts` accessors retain at
most `MAX_TRACED_GLYPHS` (65 536) painted glyphs per page and return
`Error::TooMany` past it, including when annotation appearances are merged into
the page list. The bound keeps a crafted repeated text run from growing the
output allocation without limit; the plain raster render keeps no glyph list and
is unaffected (`crates/pdf2-render/tests/glyph_trace_cap.rs`).

## Wave-18 conformance details

A stream `/Mask` stencil that declares `/ImageMask true` (or omits `/ColorSpace`
with one bit per sample, `8.9.6.3`) is decoded as the one-bit DeviceGray view it
is, so a zero sample hides and a one shows the colour image
(`tests/fixtures/mask-imagemask.pdf`, `crates/pdf2-render/tests/rendering_w18.rs`).
A tiling pattern's `/Resources` may be indirect, and its cell resolves the
dictionary before running (`tests/fixtures/pattern-indirect-resources.pdf`). An
`/ExtGState /Font [font size]` array resolves an indirect size
(`tests/fixtures/extgstate-font-indirect.pdf`). A `/ToUnicode` value that is
not a stream is not a map: extraction keeps the font encoding's characters
(`tests/fixtures/tounicode-invalid.pdf`, `tests/rendering_w18_extraction.rs`).
ASCII85's `z` shorthand is capped while expanding, so a stream of them cannot
allocate past the decode budget before refusal (`src/filter/ascii85.rs`).

## Wave-19 conformance details

An `/ActualText` marked-content sequence whose content paints no text operator
still contributes its replacement at the current text position (`14.9.4`,
`tests/fixtures/actualtext-nontext.pdf`,
`tests/rendering_w19_extraction.rs`). A simple font's `/Differences` glyph
names follow the Adobe Glyph List algorithm (`D.2`): an alternate suffix after
`.` is stripped, an underscore-joined name resolves component by component
(`f_f_i` → `ﬃ`), and `uniXXXX`/`uXXXX` names carry their code point directly
(`tests/fixtures/glyph-names-agl.pdf`).

## Wave-24 correctness details

A path segment after `h` or `re` starts a new subpath at the closed subpath's
start point, not at its last point, so the closing edge is preserved for the
following `l` or `c` (`crates/pdf2-render/src/path.rs`,
`crates/pdf2-render/tests/path_after_close.rs`). Image dimensions and bit depth
resolve when `/Width`, `/Height` or `/BitsPerComponent` is an indirect object,
across image, image-mask, stencil, soft-mask, JPX and JBIG2 paths
(`crates/pdf2-render/tests/indirect_image_entries.rs`).

## Wave-25 correctness details

Zero-length dash entries stay in the dash pattern, so `[0 10] 0 d` paints
nothing rather than collapsing to a solid line and `[5 0 5 10] 0 d` keeps its
alternating phase; the zero slot is skipped without changing parity
(`crates/pdf2-render/src/path.rs`, `crates/pdf2-render/tests/dash_zero.rs`).
Vertical writing subtracts `Tc` and single-byte-code-32 `Tw` from the downward
advance, matching §9.3.2/9.3.3 (`crates/pdf2-render/tests/vertical_writing.rs`).
An effective `/CropBox` that extends past `/MediaBox` is intersected with the
media box on both page-tree paths (`crates/pdf2-render/tests/crop_box_clip.rs`;
`tests/fixtures/cropbox.pdf` moved inside its media box while preserving its
400×400 golden).

## Unicode text authoring

`src/unicode_font/` turns text outside the Helvetica WinAnsi range into
generated PDF Type 3 fonts whose CharProcs draw the bundled GNU Unifont
16.0.04 BMP bitmaps (SIL OFL 1.1, `src/unicode_font/unifont.bin`; the source
and generator are recorded in `THIRD-PARTY-NOTICES.md` and
`src/unicode_font/README.md`). Each used glyph is a filled rectangle path in
font units with `/FontMatrix 1/1024`, `/Widths`, `/Encoding /Differences` and a
`/ToUnicode` map back to the original character; more than 255 distinct glyphs
split across additional `Pdf2Uni*` fonts. `DocumentBuilder::add_text_page`
(and `MutableDocument::add_text_page` for an opened document) keeps WinAnsi-only
lines on the built-in Helvetica face and uses generated Type 3 fonts only for
lines outside WinAnsi; those Unicode lines also wrap in
`/Span << /ActualText ... >> BDC`, so extraction and search return the logical
Unicode text while RTL runs are drawn in visual order.

Arabic letters use the Unicode presentation forms the table carries with basic
joining; combining marks are zero-width overlays on their base cluster. This is
bitmap coverage of the Unicode BMP, not an OpenType shaping engine: scripts
whose shaping needs conjuncts or reordering (for example Indic scripts beyond
base letters and marks) draw their base glyphs without those substitutions.
Characters outside the table draw the replacement glyph while `/ToUnicode`
keeps the source character; the `no_std` build without the bundled table
returns `Error::Unsupported` from Unicode authoring instead of silently
dropping text. A WinAnsi-only string keeps the existing Helvetica path in both
form and annotation appearances.

## Still unproven

These are the gaps that remain, and content using them is reported rather than
silently guessed:

- images above 16 bits per component. 16-bit samples are read big-endian and
  normalised by 65535 (`8.9.5.2`). Nearest, bilinear and the opt-in Catmull-Rom
  path above are implemented; other interpolation kernels and samples wider
  than 16 bits are not. Streaming `/Interpolate false` is nearest, while the
  existing mismatched-cache-grid blend exception is documented above.

That is the next coverage candidate: it needs an implementation first, then a page
in `calibration.pdf` whose right answer is a sentence, not a screenshot.
