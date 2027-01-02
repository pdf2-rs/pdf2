# Changelog

All notable changes to this crate are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).



## [1.96.1] — 2027-01-02

### Fixed

- **Checked `/Differences` code increment** (`#2062`): `Encoding::apply_differences` used `code += 1`, which overflows on 32-bit targets when a `/Differences` array has an integer near `usize::MAX` followed by a glyph name. Use `checked_add` and refuse with `Error::Malformed { what: "/Differences code overflow" }`. Adds `tests/encoding_differences_code_overflow.rs`.
- **`PdfDate::format` offset overflow** (`#2063`): `offset.abs()` panics on `i16::MIN` in debug builds. Use `unsigned_abs`. Adds `tests/date_offset_min.rs`.

### Improved

- **Bounded wasm glyph cache** (`#2064`): the per-page glyph cache (`BTreeMap<usize, Rc<PageGlyphs>>`) grew without limit on long documents. Keep at most 16 pages, evicting the lowest page index. Adds `crates/pdf2-wasm/src/glyph_cache.rs`, `tests/fixtures/glyph_cache_bound.pdf` (20 pages) and `crates/pdf2-wasm/tests/glyph_cache_bound.mjs`.

## [1.96.0] — 2027-01-02

### Added

- **Media clip dictionary details** (`#2050`): `MediaClipDetail`, `MediaClipKind::{Data,Section}`, `MediaPermissions`, `AlternateText` and `Document::media_clip_detail(ObjectId)` read §13.2.4 Tables 284–289: common `/Type /S /N`; `/MCD` `/D` (file spec or Form XObject stream), `/CT`, `/P` (`/Type /MediaPermissions`, `/TF`), `/Alt` (multi-language pairs), `/PL`, `/MH`, `/BE` (`/BU`); `/MCS` `/D` (next-level media object), `/Alt`, `/MH`/`/BE` (`/B`/`/E`). Bounded indirect resolution with cycle refusal, 4096-entry caps, text caps, malformed types refused.
- **Media rendition dictionary details** (`#2051`): `MediaRendition` and `Document::media_rendition(id)` read the common Table 277/278 entries (reusing `read_rendition_detail`, so `RenditionDetail` is unchanged) plus Table 279's required `/C` media-clip reference and optional `/P` / `/SP` references. `/S` must be `/MR`; `/C` must be an indirect reference to a dictionary/stream whose `/S` is `/MCD` or `/MCS` and whose `/Type`, when present, is `/MediaClip`; indirect chains bounded at 16 with cycle refusal; rendition, clip, play and screen dictionaries capped at 4096 entries.
- **OPI dictionary details** (`#2059`): `OpiDetail`, `OpiImageDetail`, `OpiProxyDetail`, `OpiResourceDetail` and `Document::page_opi_details(index)` read bounded OPI 1.3 (Tables 369/406) and OPI 2.0 (Tables 370/407) dictionaries on page image and Form XObject resources: `/Version`, `/F`, `/ID`, `/Comments`, `/Size`, `/CropRect`, `/CropFixed`, `/Position`, `/Resolution`, `/ColorType`, `/Color`, `/Tint`, `/Overprint`, `/ImageType`, `/Transparency`, `/MainImage`, `/IncludedImageDimensions`, `/IncludedImageQuality`. Bounded (4096 entries, 4096-byte names/text, 64-number arrays, cycle-detected reference chains), malformed-refusing; absent/null `/OPI` skips.
- **Function dictionary details** (`#2053`): `FunctionDetail`, `ShadingFunctionDetail` and `Document::page_shading_function_details(index)` read each page `/Resources /Shading` entry's `/Function` as a typed sampled/exponential/stitching/PostScript function dictionary, resolving indirect references and nested type 3 `/Functions` with bounded entry, depth and numeric caps; the deprecated type 1 is refused by name and the raw `ShadingFunction` model is unchanged.
- **RichMedia annotation details** (`#2054`): `RichMediaAnnotation`, `RichMediaContent`, `RichMediaAsset`, `RichMediaSettings`, `RichMediaActivation`, `RichMediaDeactivation`, `RichMediaActivationCondition`, `RichMediaDeactivationCondition` and `Document::richmedia_annotations`/`richmedia_content`/`richmedia_settings` read the RichMedia annotation, content, assets, configurations, views, settings, activation and deactivation dictionaries with bounded name-tree and entry caps.
- **Bicubic `/Interpolate` for masked images** (`#2052`): bicubic now engages for `/Mask` and `/SMask` images. `Image::mask_alpha(u, v)` samples the `/SMask` luminosity nearest; `paint_generic` skips a colour-key-masked nearest sample (backdrop shows through, 8.9.6.4) and multiplies coverage by the soft-mask luminosity (8.9.5.3), exactly as the bilinear path does, while the colour is Catmull-Rom filtered. The axis-aligned fast path keeps the opaque-only gate.
- **YCCK `/DCTDecode` images with `/Matte`** (`#2055`): a four-component JPEG with Adobe APP14 transform 2 (YCCK) and an `/SMask` `/Matte` is un-blended in the image's CMYK space before colour conversion. `jpeg-decoder`'s YCbCr-converted planes and inverted K are reconstructed to the CMYK samples the PDF `/Decode` ranges act on, exactly as the managed non-`/Matte` path does.
- **`ri` and ExtGState `/RI` rendering intents in ICC conversions** (`#2058`): `State.rendering_intent` (default 0 Perceptual, carried by `q`/`Q`) is set by the `ri` operator and ExtGState `/RI`; `g`/`rg`/`k`/`sc`/`SC`/`scn`/`SCN` and an uncoloured pattern's tint convert through `color_in_intent`. `Icc::color_with_intent` keys the transform cache by intent. Image `/Intent` and a shading's ICCBased `/Intent` keep their existing baked precedence.
- **PDF 2.0 annotation reserved `/F` bits validation** (`#2057`): wave-26 base clause `pdf2-annotation-flags` (§12.5.3, Table 167) reports an annotation `/F` that sets any bit above the defined range (bits 1–10, Invisible through LockedContents). Dispatched from all three profile paths, resolves indirect `/F`, caps annotation arrays at 4096, visits indirect annotations once.
- **PDF 2.0 form field reserved `/Ff` bits validation** (`#2056`): wave-26 `pdf2-form-field-flags` (§12.7.3, Tables 227/229/231/233) reports reserved `/Ff` bits per field type, non-integer `/Ff`, and out-of-32-bit-range `/Ff`, with inherited `/FT` via `/Parent`, bounded cycle-safe AcroForm and page-widget walks, dispatched under `pdf2`, `pdfa-1b/2b/3b/4`.

## [1.95.3] — 2027-01-02

### Security

- **Widen streaming downscale accumulators to `u64`** (`#2043`): the streaming image downscale used `u32` row sums and local sums; a large 8-bit image drawn tiny accumulated past `u32::MAX`, panicking in debug/test and wrapping silently in release. The whole-image path already sums in `u64`. The streaming path now matches it. A generated 5000x5000 Flate `/DeviceGray` and 4113x4113 Flate `/DeviceRGB` image drawn at 1x1 asserts no panic and that the painted pixel equals the whole-image path's box-filtered average.
- **Add a render fuzz target** (`#2044`): the nightly fuzz matrix only exercised the `pdf2` crate; the renderer had no fuzz target. `fuzz/fuzz_targets/render.rs` opens the fuzz input as a PDF, walks up to 4 pages, and rasterises each at scales 0.25 and 1.0 through `pdf2_render::render_page_number`. Wired into `fuzz/Cargo.toml`, the nightly matrix, and seeded with three corpus PDFs.
- **Build decrypted dictionaries in linear time** (`#2045`): `Dictionary::insert` does a linear search per entry; `decrypt_dictionary` and `encrypt_dictionary` built a fresh `Dictionary` and called `insert` once per entry, so an encrypted PDF with a 65,536-entry dictionary caused ~2.1e9 short-key comparisons from a ~500 KB file. Both now collect into `Vec<(Vec<u8>, Object)>` and convert once with the existing O(1) `Dictionary::from(vec)`. Parsed dictionaries have unique keys, so behavior and insertion order are identical. Adds maximum-size linear-time decrypt/encrypt tests and a `Dictionary::from` order-preservation regression test.
- **Escape control characters in wasm `report_json`** (`#2046`): `report_json` escaped only `\\` and `"`; a report reason is a content-stream operator, which may carry U+0001–U+0008, U+000B, U+000E–U+001F, U+007F. The old escaper passed them through raw, so `renderReport`, `renderPageToCanvas` and `renderPageWithLayers` returned invalid JSON and `JSON.parse` threw. It now escapes `\n`, `\r`, `\t`, `\b`, `\f` and `\u00xx` for the remaining C0 controls and U+007F, mirroring the CLI's `json.rs`. Adds `check-report-json.mjs`, which renders a control-byte operator and asserts `JSON.parse` round-trips the reason.
- **Neutralize terminal escape sequences in human-readable CLI output** (`#2047`): human-readable CLI output printed PDF-derived text raw to a TTY (`/Info` fields, XMP, outline titles, extracted text, stream bytes, check-finding details and the render report). A PDF string can carry ANSI/OSC escape sequences (the real vector is a UTF-16BE string behind its BOM, which decodes to arbitrary Unicode including U+001B), so `pdf2 info`, `pdf2 outlines`, `pdf2 text`, `pdf2 stream-data`, `pdf2 check` or `pdf2 render` on a crafted file wrote attacker-controlled escape sequences to the user's terminal. Adds `crates/pdf2-cli/src/term.rs` (`term_safe` drops every C0 control except `\n`/`\t`/`\r`, plus DEL and C1) and routes every human-readable print of PDF-derived text through it across 18 modules. JSON paths are untouched; binary byte-exact extraction stays raw. Adds `tests/term_safe.rs` (6 tests) covering `info`, `outlines`, `stream-data`, `page-content`, `render` and `check --strict`.

## [1.95.2] — 2027-01-01

### Fixed

- **Two-colourant `/DeviceN` tint coverage** (`#2038`): `docs/FEATURES.md` said DeviceN was unit-tested against a two-colourant space because no corpus page carries one. The new `crates/pdf2-render/tests/device_n_corpus.rs` builds a one-page PDF in-test with `/DeviceN [/A /B] /DeviceRGB` and a FunctionType 4 tint, and asserts the tint is applied and both colourants reach the alternate space. It also covers the content-stream refusal of a `/DeviceN` space with zero colourants, distinct from the existing image-path refusal.
- **Simple-font `/MissingWidth` pen advance coverage** (`#2039`): the renderer already applies `/MissingWidth`; the new `crates/pdf2-render/tests/missing_width.rs` pins it for codes above `/Widths`, below `/FirstChar`, and respects covered entries. `/Differences` maps the middle of three codes to `/space`, so the two inked `A` runs are separated by exactly the sum of the two advances.
- **1/2/4-bit bicubic interpolation coverage** (`#2040`): `docs/FEATURES.md` says 1/2/4/8/16-bit inputs are in tests; the new case in `crates/pdf2-render/tests/bicubic.rs` pins 1/2/4-bit `/Interpolate true` images through both bicubic entry points, asserts the cached tier decodes once and matches the uncached bicubic render, and proves bicubic actually engages rather than silently falling back to bilinear.

## [1.95.1] — 2027-01-01

### Performance

- **Cache decoded inline images across renders** (`#2030`): inline images have no object number, so the decoded-image cache now keys them by a 128-bit digest of the parsed dictionary and encoded samples plus the device box. A bounded LRU holds half the caller's image-cache budget and evicts independently of the XObject tier. It engages only for non-mask images above `IMAGE_CACHE_MIN_DIM` whose decode is context-independent, so small fixtures and context-dependent decodes are untouched. Measured on a generated 1600x1200 Flate inline-image fixture, 30 renders at scale 2.0, median: uncached 127.750 ms, cached 70.584 ms, first render 125.034 ms (29 hits, 1 miss).
- **Cache decoded mesh-shading geometry across renders** (`#2029`): mesh shadings (types 4-7) rebuild up to `MAX_TRIANGLES` triangles on every paint. `ImageCache` now holds decoded geometry in a 16 MiB LRU keyed by the shading stream's object id and the colour-component count it was decoded for, threaded through both the `sh` operator and PatternType 2 shading patterns. Only successful decodes are stored; malformed streams are re-reported every render. Measured on a generated type-5 mesh with 32,400 vertices / 64,082 triangles, scale 1.0, median of 30 renders: `render_page_number_cached` 58.959 ms -> 22.708 ms (32 hits, 1 miss); the uncached path is unchanged within noise.
- **Reuse text-extraction buffers and borrow page content** (`#2031`): a `TextScratch` on `Document` swaps the `Vec<Line>` allocation across extractions, a four-entry inline `PageFonts` array avoids the usual per-page font vector, and a single unfiltered, unencrypted page-content stream is borrowed from the object cache instead of copied. Output is byte-identical. Measured with `pdf2-bench --json --runs 7`, median: fixtures allocations 29,913 -> 29,428 (-1.6%), pages-100 allocations 3,209 -> 2,910 (-9.3%), pages-1000 allocations 30,980 -> 27,981 (-9.7%), pages-1000 alloc_bytes 4,514,813 -> 3,644,627 (-19.3%), stream-1mb alloc_bytes 6,305,034 -> 5,256,330 (-16.6%).
- **Cache repeated wasm accessor work** (`#2032`): `PdfDocument` now caches successful read-only document-level, per-page, per-page numeric, field-choice and metadata accessor results. Errors are never cached; budget setters clear the cache. Authoring methods re-open the original bytes and return new ones, so they need no invalidation. Measured with a Node loop, 7 runs, median: total 53.709 ms -> 8.789 ms (-83.6%); `structureTree` 11.005 -> 0.085 ms, `annotations` (2000 calls) 6.228 -> 0.203 ms, `viewerPreferences` 4.806 -> 0.108 ms, `links` (2000) 4.635 -> 0.245 ms. `bench.mjs` total render stayed within contention noise (baseline 765.69 ms).

## [1.95.0] — 2027-01-01

### Added

- **Font descriptor details** (`#2016`): `FontDescriptorDetail`, `FontDescriptorStyle`, `FontDescriptorFlags`, `Document::page_font_descriptors` and `page_font_descriptor` read bounded Table 122 fields, Panose style, font-file refs and simple/composite fallback (core API).
- **CID font descendant details** (`#2017`): `CidFontDetail`, `CidSystemInfo`, `CidToGidMap` and metric entries with `Document::page_cid_fonts` read CIDFontType0/2 descendants, `/DW`/`/W`/`/DW2`/`/W2` and `/CIDToGIDMap` (core API).
- **Type 3 font details** (`#2019`): `Type3FontDetail`, `Type3FontResources` and `Type3CharProc` with `Document::page_type3_fonts` read boxes, matrices, charprocs, resources summary, encoding, widths and `/ToUnicode` presence (core API).
- **Font encoding dictionary details** (`#2021`): `FontEncodingDetail`, `FontEncodingDifference`, `FontCMapDetail`, `FontCMapSystemInfo`, `FontUseCMap` and `Document::page_font_encodings` read predefined names, encoding dictionaries and embedded CMap details (core API).
- **Form `/DR` non-font resource aliases** (`#2015`): `FormDefaultResourceAlias`, `FormDefaultResourceDetail` and `Document::form_default_resource_aliases` read `/DR` ExtGState, Pattern, Shading, XObject and Properties aliases (core API).
- **Outline existence check** (`#2014`): `Document::has_outlines` checks the outline root and first item without building the tree; wasm `hasOutlines` consumes it (core + wasm).
- **Link existence check** (`#2020`): `Document::has_links` scans annotations for the first valid link under existing caps/errors; wasm `hasLinks` consumes it (core + wasm).
- **Form field existence check** (`#2022`): `Document::has_form_fields` early-exits over `/AcroForm /Fields` with existing tree caps/errors; wasm `hasForms` consumes it (core + wasm).
- **Attachment existence check** (`#2024`): `Document::has_attachments` early-exits over `/Names /EmbeddedFiles` while matching existing tree errors/caps; wasm `hasAttachments` consumes it (core + wasm).
- **Wasm single-paint canvas and glyph render** (`#2023`): `renderPageToCanvasWithGlyphs` paints one traced cached render and returns report, glyph positions and glyph text without a second traced paint (wasm).

## [1.94.1] — 2027-01-01

### Performance

- **Renderer small-image cache**: the cache hit predicate now matches the insert predicate (`cache_allows_fallback` plus colour-context check), restoring repeated small-image reuse in default builds (`#2001`).
- **Type 3 glyph decoding**: rendered Type 3 charprocs are cached per walk in a bounded 256-entry LRU keyed by charproc object id, avoiding repeated stream clone/decode for repeated glyphs; the runner moved to `walk_type3.rs` (`#2006`).
- **Image XObject decoding**: direct-dictionary image streams are decoded under the cached object borrow instead of deep-cloning the compressed payload first, with fallback for indirect entries and special cases (`#2009`).
- **Text extraction form allocations**: the `/Do` path borrows the form name and `form_matrix` uses a fixed six-element array instead of a heap vector (`#2000`).
- **Additional-actions borrows**: catalog and page `/AA` readers borrow the cached catalog/page dictionary and clone only `/AA` (`#2002`).
- **Catalog permission reads**: `Document::catalog_permissions` borrows the catalog and clones only `/Perms` (`#2004`).
- **Destination detail reads**: outline and open-action destination detail readers borrow the catalog and clone only `/Outlines` or `/OpenAction` (`#2003`).
- **Action chain reads**: open-action and field-action `/Next` readers borrow the catalog/field object and clone only the relevant action entry (`#2008`).
- **Open-action readers**: extended/launch/Mac/Unix/Windows open-action readers borrow the catalog and clone only `/OpenAction` (`#2010`).
- **Annotation readers**: annotation dictionary and flag/id readers borrow cached pages through `with_page` instead of cloning page contents (`#2007`).
- **Wasm metadata**: valid UTF-8 metadata bytes are moved into the result string instead of copied through lossy conversion (`#1999`).
- **Wasm page labels**: `pageLabels` and `pageIndexForLabel` share a cached label vector, avoiding repeated label generation (`#2011`).

## [1.94.0] — 2027-01-01

### Added

- **Page colour-space resource details** (`#1987`): `PageColorSpaceResource`, `PageColorSpaceDetails` and per-family types read `/Resources /ColorSpace` calibration, Lab, ICC, indexed, Separation, DeviceN and Pattern entries; `MutableDocument` set/clear methods author named resources while preserving unrelated entries (core API).
- **Shading resource details** (`#1988`): bounded shading resource models read types 1–7 (`/ShadingType`, colour space, background, bbox, domain, matrix, function, extend, coords, mesh parameters); `MutableDocument` set/clear methods author resources and preserve existing stream payloads (core API).
- **Pattern resource details** (`#1986`): tiling and shading pattern details read `/PatternType`, paint/tiling type, bbox, steps, matrix, resources and shading; `MutableDocument` set/clear methods author page-local entries (core API).
- **Form and PS XObject dictionary details** (`#1985`): read-only `Document::page_xobject_details` returns bounded Form details (`/FormType`, `/BBox`, `/Matrix`, `/Resources`, `/Group`, `/Ref`, metadata/OPI/OC/name) and PostScript `/Level1` (core API).
- **Image object dictionary details** (`#1989`): `ImageObjectDetail` reads `/Decode`, `/ImageMask`, `/Mask`, `/SMask`, `/Matte`, `/Interpolate` and `/Intent`; `ImageObjectEntries` and `MutableDocument` set/clear methods author decode/mask/interpolate entries (core API).
- **Image alternate images** (`#1990`): `ImageAlternate`/`ImageAlternateEntry` read `/Alternates` entries (`/Image`, `/DefaultForPrinting`, `/OC`) and `MutableDocument` set/clear methods author them atomically (core API).
- **Optional content on XObjects** (`#1994`): `XObjectOptionalContent`/`PageXObjectOptionalContent` read and `MutableDocument` set/clear methods author `/OC` OCG/OCMD/array entries on page XObjects (core API).
- **Public font `/ToUnicode` mappings** (`#1992`): `FontUnicodeMap`, `FontCodeSpaceRange` and `FontUnicodeEntry` expose bounded codespace/bfchar/bfrange mappings through `Document::page_font_unicode_map` (core API).
- **Single-pass named destination details** (`#1993`): `NamedDestinationDetail` and `Document::named_destinations_detail` resolve each `/Dests` and `/Names /Dests` entry once; wasm `namedDestinations` consumes the result (core + wasm).
- **Single-pass outline projection** (`#1995`): `OutlineProjectionItem` and `Document::outline_projection` collect items, `/Next` action chains, destination views and `/C` styling in one walk; wasm `outlines` consumes it (core + wasm).
- **Optional content groups with usage** (`#1996`): `OptionalContentGroupWithUsage`/`OptionalContentWithUsage` return groups with `/Usage` in one `/OCProperties` parse; wasm `layers` consumes it (core + wasm).
- **Single-pass link details with views** (`#1997`): `LinkDetailView` and `Document::link_details_with_views_on` return action steps and local/remote destination views in one annotation pass; wasm `links` consumes it (core + wasm).

## [1.93.1] — 2027-01-01

### Performance

- **Wasm document open**: `open` and `PdfDocument` now adopt the wasm-bindgen-owned byte buffer instead of copying the whole file again through `&[u8]` (`#1970`).
- **Wasm canvas rendering**: `paint_canvas` builds `ImageData` from a wasm-memory `Clamped` view of the rendered pixels, removing the full-frame `Uint8ClampedArray` allocation and copy (`#1974`).
- **Wasm glyph access**: `glyphs` builds a `Float64Array` directly from the cached glyph numbers instead of cloning the `Vec<f64>` first (`#1972`).
- **Wasm text cache**: `text(index)` caches the last successful page extraction, so repeated re-renders of the same page skip re-running the text interpreter; errors are not cached (`#1975`).
- **Wasm page size**: `pageSize` builds its two-element `Float64Array` directly instead of allocating a temporary `Vec<f64>` (`#1977`).
- **Wasm render report**: the report JSON is built in one pre-sized string with inline escaping instead of per-reason strings and joins (`#1979`).
- **Renderer page lookup**: annotation drawing borrows the cached page dictionary and clones only `/Annots` instead of deep-cloning the whole page per render (`#1971`).
- **Renderer resources**: the page `/Resources` dictionary is cloned once per render and shared by `Rc` between content and annotation passes (`#1973`).
- **Optional-content catalog reads**: optional-content and output-intent queries borrow the catalog and clone only the requested entry instead of deep-cloning the catalog (`#1976`, `#1978`).
- **Text extraction character counts**: `Font::decode_into` returns the appended character count so text extraction no longer rescans every appended run with `chars().count()` (`#1980`).
- **Stream filter parsing**: `FilterSpec::from_dict` builds the returned spec vector in one pass without intermediate filter and parameter vectors, preserving validation order (`#1981`).

## [1.93.0] — 2026-12-31

### Added

- **ExtGState `/FL` flatness tolerance** (`#1955`): parallel read and set/clear APIs for the Table 57 flatness entry, preserving other ExtGState keys and page-local resources (core API).
- **ExtGState `/CA` and `/ca` constant alpha** (`#1956`): read and set/clear APIs for stroking and non-stroking alpha with bounded `0..=1` validation (core API).
- **ExtGState line state** (`#1957`): read and set/clear APIs for `/LW`, `/LC`, `/LJ`, `/ML` and `/D` dash arrays (core API).
- **ExtGState `/Font` entry** (`#1958`): read and set/clear APIs for the `/Font [font size]` selection, resolving indirect font references (core API).
- **ExtGState `/BM` blend mode** (`#1959`): read and set/clear APIs for blend-mode names and fallback arrays using the standard mode set (core API).
- **ExtGState `/BG`, `/BG2`, `/UCR` and `/UCR2` functions** (`#1960`): read and set/clear APIs for black-generation and undercolour-removal function entries (core API).
- **Screen annotation `/A` actions** (`#1961`): read and set/clear APIs for Screen annotation action dictionaries, sharing the structured action model (core API).
- **Page default colour-space resources** (`#1962`): read and set/clear APIs for `/Resources /ColorSpace` `/DefaultGray`, `/DefaultRGB` and `/DefaultCMYK` entries (core API).
- **ExtGState `/SMask` soft masks** (`#1963`): read and set/clear APIs for `/SMask /None` and bound mask dictionaries (core API).
- **Image XObject `/Intent`** (`#1964`): read and set/clear APIs for image rendering intents in page XObject resources (core API).
- **Form XObject `/Ref` reference dictionaries** (`#1965`): read and set/clear APIs for `/F`, `/Page` and `/ID` reference entries, preserving stream payloads (core API).
- **External stream file keys** (`#1966`): read and set/clear APIs for `/F`, `/FFilter`, `/FDecodeParms` and `/DL` on stream objects (core API).

## [1.92.1] — 2026-12-31

### Performance

- **Wasm canvas ImageData copies**: canvas rendering now builds a `Uint8ClampedArray` through a memcpy and passes it to `ImageData`, avoiding element-by-element slice conversion (`#1941`).
- **Wasm search output builders**: `search`, `searchMatches` and `searchTexts` reserve exact output capacity and push scalars directly instead of growing vectors through temporary arrays (`#1939`).
- **Wasm span and glyph builders**: `spans` and `glyphs` push coordinates directly instead of creating per-item temporary arrays (`#1940`).
- **Wasm page content streams**: `pageContentStreams` iterates borrowed page content ids instead of cloning the page's `Contents` vector (`#1944`).
- **Wasm image page data**: `addImagePage` bindings take a direct byte slice, removing the `JsValue` clone, cast and intermediate `Vec` copy (`#1942`).
- **Borrowed pages in renders and inventory**: public `Document::with_page` lets page-index render entry points and page inventory readers borrow cached pages instead of cloning them and their `Contents` vectors (`#1946`, `#1948`).
- **Image resource borrowing**: renderer `draw_image` borrows the XObject dictionary entry instead of cloning it, and inline `/SMask` streams are borrowed as `Cow` rather than cloned (`#1945`, `#1947`).
- **Page content cache**: new cache inserts skip the order-queue retain scan while preserving duplicate-entry LRU behavior (`#1943`).
- **Page label queries**: label presence/count are computed from rules without formatting every page label, and `Document::page_label(index)` computes one label for the wasm `pageLabel` binding (`#1949`, `#1950`).

## [1.92.0] — 2026-12-31

### Added

- **Sound object dictionaries** (`#1923`): `SoundObject` reads and authors `/Type /Sound` stream entries (`/R`, `/C`, `/B`, `/E`, `/CO`, `/CP`) while preserving stream bytes and unrelated keys (core API).
- **Collection split dictionaries** (`#1924`): `CollectionSplit` reads and authors `/Collection /Split` direction and position through mutable and builder APIs (core API).
- **ExtGState `/AIS` and `/TK`** (`#1925`, `#1926`): parallel read and set/clear APIs for alpha-is-shape and text-knockout flags, preserving other ExtGState entries and resources (core API).
- **ExtGState `/SA` and `/SM`** (`#1927`): read and set/clear APIs for automatic stroke adjustment and smoothness tolerance (core API).
- **ExtGState `/HTO`** (`#1928`): read and set/clear APIs for the PDF 2.0 halftone origin array (core API).
- **Common rendition dictionary details** (`#1932`): `RenditionDetail` reads and authors `/N`, `/MH` and `/BE` entries while preserving rendition type, streams and unrelated keys (core API).
- **Selector rendition `/R`** (`#1929`): `SelectorRendition` reads and authors bounded recursive rendition arrays with cycle and depth validation (core API).
- **Launch `/Mac` and `/Unix` compatibility entries** (`#1930`, `#1931`): parallel read and setter APIs preserve deprecated/undefined platform values verbatim while preserving launch action keys (core API).

## [1.91.1] — 2026-12-31

### Fixed

- **Movie dictionary setter caps**: aspect, rotate and poster setters now re-check the 4,096-entry cap before writing (`#1907`).
- **Rectilinear measure validation**: nested NumberFormat `/F` accepts only `D`/`F`/`R`/`T`, and present `/Type`/`/Subtype` entries must be names instead of being treated as absent (`#1908`, `#1913`).
- **Annotation `/AA` triggers**: `/Fo` and `/Bl` are restricted to widgets on read, and pointer-trigger authoring preserves `/PO` `/PC` `/PV` `/PI` and unknown triggers (`#1909`, `#1912`).
- **OC usage authoring**: `/User` authoring now updates indirect `/Usage` objects in place, preserving shared references (`#1910`).
- **OCMD canonical ids**: membership reads and edits canonicalize generation aliases before cycle checks and object updates (`#1911`, `#1918`).
- **OC configuration pre-check**: direct `/Intent` arrays are length-checked before resolution/cloning (`#1916`).
- **Bounded direct-array reads**: PointData `/XPTS`/point arrays and Collection color arrays are length-checked before resolution/cloning (`#1915`, `#1919`).
- **Annotation `/P` null**: an indirect `/P` reference to null is treated as absent, matching direct null (`#1917`).
- **Movie activation**: boolean `/A` is treated as no activation dictionary, and indirect array elements in time, scale and position entries are resolved (`#1920`, `#1921`).

## [1.91.0] — 2026-12-31

### Added

- **Rectilinear measure arrays and number formats** (`#1894`): `RectilinearMeasure`/`NumberFormat` read page and annotation `/Measure` rectilinear dictionaries, including `/X`, `/Y`, `/D`, `/A`, `/T`, `/S`, `/O`, `/CYX` and nested number formats; `MutableDocument` set/clear methods author them (core API).
- **Movie annotations and movie dictionaries** (`#1895`): `MovieAnnotation`/`MovieDictionary` read `/Subtype /Movie` annotations, file specs, aspect, rotation and poster; `MutableDocument` helpers author them (core API).
- **OCMD membership policy** (`#1891`): `OptionalContentMembership` reads `/OCGs` and `/P` (`AllOn`/`AnyOn`/`AnyOff`/`AllOff`); `MutableDocument` setters author policy and groups while preserving `/VE` (core API).
- **Optional-content configuration `/Intent`** (`#1893`): default and named configuration intent names/arrays read and author through parallel types and methods (core API).
- **Viewport `/PtData` point data** (`#1897`): `PointData` reads `/Type /PtData`, `/Subtype /Cloud`, `/Names` and `/XPTS`; `MutableDocument` set/clear methods author it (core API).
- **Annotation `/AA` page-event triggers** (`#1898`): `AnnotationPageEventActions` reads `/PO` `/PC` `/PV` `/PI`; `MutableDocument` merges or clears them (core API).
- **Annotation `/P` page references** (`#1899`): `AnnotationPageReference` reads canonical page references; `MutableDocument` setter/clear author them (core API).
- **OCG usage `/Zoom` ranges** (`#1902`): `OptionalContentUsageZoom` reads and authors `/Zoom` min/max magnification bounds (core API).
- **OCG usage `/User` audiences** (`#1901`): `OptionalContentUsageUser` reads and authors `/User` audience type and names (core API).
- **Collection colors** (`#1900`): `CollectionColors` reads RGB color entries; `MutableDocument` and builder helpers author them (core API).
- **Slideshow dictionary detail** (`#1903`): `SlideshowDetail`/`SlideshowResource` read and author slideshow resources and `/StartResource` (core API).
- **Movie activation dictionaries** (`#1904`): `MovieActivation` reads and authors `/A` activation entries including start, duration, rate, volume, mode and window settings (core API).

## [1.90.1] — 2026-12-31

### Fixed

- **Field lock `/Fields` requirement**: `/Lock /Action /Include` and `/Exclude` now require a non-empty `/Fields` array on read and authoring, and authoring always emits it (`#1876`).
- **Seed-value policy hash bytes**: `/SignaturePolicyHashValue` now round-trips PDF byte-string bytes losslessly instead of decoding arbitrary bytes as text, with a raw-byte accessor (`#1878`).
- **OC configuration aggregate budget**: authoring now enforces the reader's 65,536 aggregate `/ON` + `/OFF` entry budget across all configurations before mutation (`#1877`).
- **OC configuration string reads**: selected-configuration `/AS` accepts only a PDF name, and configuration `/Name` rejects empty names and enforces encoded/decoded byte bounds before decoding (`#1883`, `#1887`).
- **ExtGState authoring validation**: existing resource-map names and state entries are validated with the reader's rules before writing, and indirect chains of exactly 32 references are accepted (`#1879`, `#1888`).
- **OCMD `/VE` alias resolution**: visibility expressions return the terminal OCG object id when operands use alias chains (`#1885`).
- **Launch `/Win` authoring caps**: resulting `/Win` and containing `/Launch` action dictionaries are bounded at 4,096 entries before mutation (`#1882`).
- **Template authoring validation**: existing `/Names /Templates` targets are validated before rewriting (`#1880`).
- **Named renditions**: resolved rendition ids are canonicalized for both returned ids and cycle/duplicate checks (`#1881`).
- **Alternate presentations**: target slideshow dictionaries are capped at 4,096 entries and `/StartResource` text is bounded before decoding (`#1884`, `#1889`).
- **TrapNet `/FontFauxing`**: references must resolve to existing `/Type /Font` dictionaries with bounded entries on read and write (`#1886`).

## [1.90.0] — 2026-12-31

### Added

- **Form field `/Lock` dictionaries** (`#1860`): `FormFieldLock` and `Document::{form_field_lock,form_field_locks}` read lock action, fields and permissions; `MutableDocument::{set_form_field_lock,clear_form_field_lock}` author or clear them (core API).
- **Form field `/SV` seed-value dictionaries** (`#1868`): `FieldSeedValue` and nested timestamp/certificate models read bounded seed values; `MutableDocument::{set_field_seed_value,clear_field_seed_value}` author or clear them (core API).
- **Launch action `/Win` platform dictionaries** (`#1861`): `LaunchWinDetail`/`LaunchWinOperation` read `/F`, `/D`, `/O` and `/P`; a `MutableDocument` setter authors or clears `/Win` while preserving launch keys (core API).
- **Catalog `/Names /Templates`** (`#1862`): `Document::named_templates` reads the bounded template name tree; `MutableDocument` set/remove/clear methods author it (core API).
- **Page `/TemplateInstantiated`** (`#1863`): `Document::page_template_instantiated` reads the flag; `MutableDocument::set_page_template_instantiated` writes or clears it (core API).
- **Catalog `/Names /Renditions`** (`#1864`): `Document::{named_renditions,named_rendition}` read the bounded rendition name tree; `MutableDocument` set/clear methods author it (core API).
- **Catalog `/Names /AlternatePresentations`** (`#1867`): `Document::named_alternate_presentations` reads the bounded tree; `MutableDocument` set/remove/clear methods author it (core API).
- **Optional-content configuration `/Creator`** (`#1865`): `Document::{optional_content_configuration_creator,optional_content_default_creator}` read creator text; `MutableDocument` setters author or clear it (core API).
- **OCMD `/VE` visibility expressions** (`#1870`): `OptionalContentVisibilityExpression` and `Document::optional_content_membership_visibility` read bounded and/or/not trees; `MutableDocument::set_optional_content_membership_visibility` authors or clears them (core API).
- **Sound annotations** (`#1869`): `SoundAnnotation` and `Document::sound_annotations` read `/Subtype /Sound` details; `MutableDocument::add_sound_annotation` and setters author them (core API).
- **TrapNet annotations** (`#1871`): `TrapNetAnnotation`/`TrapNetProperties` and `Document::trapnet_annotations` read `/TrapNet` properties; `MutableDocument` add/set/clear methods author them (core API).
- **ExtGState `/UseBlackPtComp`** (`#1872`): `Document::page_ext_gstate_black_point_states` reads the PDF 2.0 black-point entry; `MutableDocument` setter/clear methods author it while preserving other ExtGState keys (core API).

## [1.89.1] — 2026-12-31

### Fixed

- **Thread action `/F` reference chains**: resolve `/F` indirect chains with cycle detection and a depth cap instead of recursing forever on self or mutual references (`#1845`).
- **SubmitForm aggregate budget**: share one action budget across every SubmitForm link on a page so `/Fields` counts are bounded across the whole page (`#1846`).
- **SubmitForm `/F` validation**: refuse an empty `/F` URL on read, matching authoring (`#1847`).
- **Launch action file specifications**: cap `/F` file-specification dictionaries in `/Launch` actions (`#1844`).
- **URI, transition and rendition authoring caps**: refuse rewritten `/A` dictionaries that would exceed 4096 entries, preserving unrelated keys such as `/Next` and leaving the document unchanged on refusal (`#1850`, `#1849`, `#1852`).
- **Movie authoring caps**: enforce the reader's target-annotation and `/A` dictionary limits before mutating (`#1848`).
- **Stamp `/Contents` type**: reject a present non-string `/Contents` as malformed instead of treating it as absent (`#1851`).
- **PrinterMark `/MN` validation**: require the authoring rules on read (non-empty, at most 64 bytes, no control characters) (`#1853`).
- **ExData key validation**: reject empty or NUL-containing entry keys, duplicate keys and NUL in `/Type` or `/Subtype` on read (`#1854`).
- **Widget `/MK` authoring cap**: enforce the 4096-entry `/MK` limit on existing and resulting dictionaries (`#1856`).
- **Named pages name-tree node cap**: bound `/Names /Pages` node dictionaries like named appearance trees (`#1855`).
- **Page `/DPart` target cap**: bound target `/DPart` dictionaries at 4096 entries (`#1857`).

## [1.89.0] — 2026-12-30

### Added

- **Page preferred zoom `/PZ`** (`#1829`): `Document::page_preferred_zoom` reads finite positive `/PZ` values; `MutableDocument::set_page_preferred_zoom` writes or clears them while preserving page keys.
- **Page `/DPart` linkage** (`#1831`): `Document::page_dpart` validates and returns a page's `/DPart` target; `MutableDocument::{set_page_dpart,clear_page_dpart}` author or remove it after checking `/Type /DPart`.
- **Catalog base URI `/URI /Base`** (`#1830`): `Document::document_base_uri` reads bounded ASCII base URIs; `MutableDocument::{set_document_base_uri,clear_document_base_uri}` write or clear them while preserving other catalog and `/URI` entries.
- **Named appearance streams `/Names /AP`** (`#1832`): `NamedAppearanceStream`, `Document::named_appearance_streams`/`named_appearance_stream`/`named_appearance_stream_data` read, look up and decode the bounded name tree; `MutableDocument::{set_named_appearance_stream,clear_named_appearance_stream}` author it while preserving sibling name trees.
- **Named visible pages `/Names /Pages`** (`#1833`): `NamedPage`/`NamedPageEntry`/`NamedPageTarget` and `Document::named_pages` read the bounded name tree; `MutableDocument::{set_named_page,remove_named_page,clear_named_pages}` author entries with page-target validation.
- **Transition actions `/Trans`** (`#1834`): parallel `TransitionAction` and `Document::page_annotation_transition_actions` read `/S /Trans` with its required `/Trans` dictionary; `MutableDocument::set_page_annotation_transition_action` writes or clears it using the bounded page transition model.
- **URI action `/IsMap`** (`#1836`): `UriActionDetail` and `Document::page_annotation_uri_actions` read `/URI` and optional boolean `/IsMap`; `MutableDocument::set_page_annotation_uri_action` authors it while preserving unrelated action keys.
- **Launch action `/NewWindow`** (`#1835`): `LaunchActionDetail` and `Document::page_annotation_launch_actions`/`page_annotation_launch_action_details`/`open_action_launch_action` read `/F` and `/NewWindow`; `MutableDocument::{set_page_annotation_launch_action,set_page_annotation_launch_action_detail}` author them while preserving legacy launch entries.
- **Thread action `/B` bead selector** (`#1837`): parallel `ThreadActionDetail`/`ThreadDestination`/`ThreadBeadSelector` models and `Document::page_annotation_thread_actions` read `/D` thread destinations and `/B` bead references or indices; `MutableDocument::{set_page_annotation_thread_bead,set_page_annotation_thread_action}` author them.
- **Submit-form action `/CharSet`** (`#1838`): `SubmitFormAction` and `Document::page_annotation_submit_form_actions` read SubmitForm `/F`, `/Fields`, `/Flags` and bounded ASCII `/CharSet`; `MutableDocument::set_page_annotation_submit_form_action` authors them.
- **Annotation `/ca` non-stroking opacity** (`#1839`): `AnnotationAlphaDetail` and `Document::page_annotation_alpha_details` read finite `0..=1` `/ca` values (defaulting absent values to 1); `MutableDocument::set_page_annotation_alpha` writes or clears `/ca` while preserving `/CA`.
- **PrinterMark annotations `/MN`** (`#1840`): `PrinterMarkAnnotation` and `Document::printer_mark_annotations` read `/Subtype /PrinterMark` names, geometry and appearance references; `MutableDocument::{add_printer_mark_annotation,set_page_annotation_printer_mark_name}` author PrinterMark annotations and their `/MN` names.

## [1.88.1] — 2026-12-30

### Fixed

- **Annotation `/Lang` read validation** (`#1808`): empty strings and control characters are refused on read, matching `/Lang` authoring.
- **Annotation `/IT` read control characters** (`#1809`): `/IT` names carrying control bytes are refused on read, matching authoring.
- **Stamp `/IT` validation** (`#1810`): stamp annotation `/IT` is validated against `Stamp`, `StampSnapshot` and `StampImage` on read.
- **Empty `/ExData` names** (`#1812`): empty `/Type` and `/Subtype` names in annotation `/ExData` dictionaries are refused on read.
- **Link `/PA` original URI validation** (`#1813`): empty strings and control characters in `/PA /URI` are refused on read, matching authoring.
- **Optional-content usage application names** (`#1814`, `#1815`): empty `/Event` and `/Category` names are refused on read, and authored usage names reject embedded NUL bytes through the shared name validator.
- **Action dictionary caps** (`#1816`, `#1817`, `#1818`, `#1819`, `#1820`, `#1821`, `#1823`): `/Sound` action and sound stream dictionaries, `/Movie` action and target annotation dictionaries, `/GoTo3DView` action and target annotation dictionaries, and `/Rendition /AN` annotation dictionaries are capped at 4096 entries.
- **Widget `/MK` caps** (`#1824`): `/MK` and `/MK /IF` dictionaries are capped at 4096 entries.
- **Movie action authoring overlay** (`#1822`): existing `/A` action dictionaries are now resolved through the `MutableDocument` overlay rather than the base document, preserving edits to indirectly referenced action dictionaries.

### Performance

- **`/ExData` duplicate-key detection** (`#1811`): authored ExData entry keys are checked with a `BTreeSet` instead of a linear scan.
- **Annotation `/Path` parsing** (`#1825`): segment coordinates are parsed directly without allocating an intermediate `Vec` per segment.

## [1.88.0] — 2026-12-30

### Added

- **Stamp annotation `/Name` and `/IT`** (`#1785`): parallel `StampAnnotation` and `Document::stamp_annotations` read `/Name`, PDF 2.0 `/IT` (`Stamp`, `StampSnapshot`, `StampImage`) and `/Contents`; `MutableDocument::set_page_annotation_stamp_name`/`set_page_annotation_stamp_intent` write or clear them atomically.
- **Common annotation `/Lang`** (`#1786`): `Document::page_annotation_languages` reads bounded `/Lang` text strings on annotations in `/Annots` order; `MutableDocument::set_page_annotation_language` writes or removes them.
- **Annotation `/ExData` external-data dictionaries** (`#1788`): `AnnotationExData`/`AnnotationExDataValue` and `Document::page_annotation_exdata` read bounded `/ExData` dictionaries with `/Type`, `/Subtype` and scalar entries; `MutableDocument::set_page_annotation_exdata` writes or clears them.
- **PDF 2.0 annotation `/Path` geometry** (`#1787`): `AnnotationPathSegment`/`AnnotationPathAnnotation` and `Document::page_annotation_paths` read move/line/curve `/Path` arrays on Ink, Polygon and PolyLine annotations with finite-coordinate and segment caps; `MutableDocument::set_page_annotation_path` and clear author or remove them.
- **Widget `/MK` caption and icon entries** (`#1792`): `AnnotationIconFit`/`WidgetAppearanceEntries` and `Document::page_annotation_mk_entries` read `/TP` (0..=6), `/IF`, `/RC`, `/AC`, `/I`, `/RI` and `/IX`; `MutableDocument::set_page_annotation_mk_entries` merges or clears them while preserving existing `/MK` fields.
- **Link `/PA` original URI action** (`#1791`): `Document::page_link_original_uris` reads legacy `/PA` URI actions on Link annotations; `MutableDocument::set_page_link_original_uri` writes or clears `/PA` without changing `/A` or `/Dest`.
- **Redact `/RO` replacement appearance** (`#1789`): `RedactReplacement` and `Document::redact_replacements`/`redact_replacement_appearances` read `/RO` Form XObject references; `MutableDocument::set_page_annotation_redact_replacement` validates and writes or clears them.
- **Screen annotations** (`#1790`): `ScreenAnnotation` and `Document::screen_annotations` read `/Screen` annotations; `MutableDocument::add_screen_annotation` and title/content setters author them with a minimal valid Form appearance.
- **Line and Polygon/PolyLine `/IT` intents** (`#1794`): `Document::page_annotation_intents` reads bounded subtype-specific intents; `MutableDocument::set_page_annotation_intent` validates per subtype and writes or clears `/IT`.
- **Annotation `/StructParent`** (`#1793`): `Document::page_annotation_struct_parents` reads non-negative `/StructParent` keys; `MutableDocument::set_page_annotation_struct_parent` writes or removes them.
- **Popup `/Open`** (`#1795`): `Document::page_popup_open_states` reads popup `/Open` booleans; `MutableDocument::set_page_annotation_popup_open` writes or clears them on `/Popup` targets.
- **Page `/StructParents`** (`#1796`): `Document::page_struct_parents` reads the page's non-negative `/StructParents` integer; `MutableDocument::set_page_struct_parents` writes or removes it.
- **Per-page `/OutputIntents` overrides** (`#1798`): `Document::page_output_intents` reads PDF 2.0 page-level output-intent overrides using the catalog validation rules; `MutableDocument::set_page_output_intents`/`clear_page_output_intents` author or clear them without touching catalog intents.
- **Optional-content configuration `/AS` usage applications** (`#1800`): `OptionalContentUsageApplication` and `Document::optional_content_usage_applications` read named configuration `/AS` arrays (`/Event`, `/Category`, `/OCGs`); `MutableDocument::set_optional_content_usage_applications` writes or clears them.
- **Portfolio collection item `/CI` values** (`#1797`): `CollectionItemValues`/`CollectionItemValue` and `Document::collection_item_values` read `/CI` dictionaries on embedded file specs; `MutableDocument::set_collection_item_value`/`clear_collection_item_value` author them by file name.
- **Catalog `/NeedsRendering`** (`#1799`): `Document::needs_rendering` reads the PDF 2.0 flag; `MutableDocument::set_needs_rendering` writes or removes it.
- **`/Sound` actions** (`#1801`): `SoundAction` and `Document::page_annotation_sound_actions` read Link `/A` `/Sound` actions with Sound stream and volume validation; `MutableDocument::set_page_annotation_sound_action` authors or clears them.
- **`/Movie` actions** (`#1802`): `MovieAction`/`MOVIE_OPERATIONS` and `Document::page_annotation_movie_actions` read Link `/A` `/Movie` actions with Movie annotation and operation validation; `MutableDocument::set_page_annotation_movie_action` authors or clears them.
- **`/Rendition` actions** (`#1804`): `RenditionAction`/`RENDITION_OPERATION_MAX` and `Document::page_annotation_rendition_actions` read Link `/A` `/Rendition` actions with MR/SR rendition, optional Screen annotation and OP 0..=4 validation; `MutableDocument::set_page_annotation_rendition_action` authors or clears them.
- **`/GoTo3DView` actions** (`#1803`): `GoTo3DView`/`GoTo3DViewTarget` and `Document::page_annotation_goto3dview_actions` read Link `/A` `/GoTo3DView` actions with 3D annotation target and view selection validation; `MutableDocument::set_page_annotation_goto3dview_action` authors or clears them.

## [1.87.1] — 2026-12-30

### Fixed

- **FreeText callout coordinate cap** (`#1769`): `MutableDocument::set_free_text_annotation` now caps authored `/CL` callout points at 2048 (4096 coordinates), matching the reader's `annotation_numbers` cap instead of writing documents its own reader refused.
- **Bounded form `/RV` stream decoding** (`#1770`): `form_field_metadata` decodes stream-valued `/RV` rich-text entries with the encoded text limit instead of the general stream limit, preventing compressed `/RV` streams from inflating past the text cap.
- **Popups between duplicate `/Annots` entries** (`#1771`): `set_page_annotation_popup` rejects two distinct annotation indices that resolve to the same indirect object, preventing self-referential `/Popup`/`/Parent` cycles.
- **`/GoToDp` `/Dp` target validation** (`#1772`): read and authoring paths now require a `/Dp` reference to resolve to a dictionary with `/Type /DPart` (Table 206), refusing wrong, missing, non-name or dangling `/Type` values.
- **PDF 2.0 `/U` annotation border style** (`#1773`): `BORDER_STYLES`, annotation border readers/writers and CLI `--border-style` now accept `/U` (underline) as well as `S`, `D`, `B` and `I`.
- **Scalar `/MaxLen` validation** (`#1774`): `Field::max_length` now rejects negative integers and non-integer scalar `/MaxLen` values as malformed instead of returning negative lengths or silently ignoring the entry.
- **Strict annotation dash arrays** (`#1775`): reading `/BS /D` and `/Border` dash patterns now returns `TooMany` past 4096 entries and refuses non-array, non-number, negative or non-finite entries instead of silently truncating or accepting them.
- **Bounded PDF/A blend-mode validation** (`#1776`): annotation blend validation scans at most 4096 `/BM` entries, reports a finding when more exist, and avoids cloning large arrays during PDF/A checks.
- **PresSteps builder OCG validation** (`#1777`): `DocumentBuilder::set_presentation_steps` now rejects `SetOCGState` actions naming undeclared optional-content groups instead of accepting any group id.
- **Empty GoToE/GoToDp names on read** (`#1778`): `/GoToE /F` (including `/UF`) and `/GoToDp /Dp` string/name entries that are empty are now refused as malformed, matching authoring validation and restoring read/write round-trip consistency.
- **Aggregate PresSteps action budget** (`#1779`): mutable and builder PresSteps authoring now validate all `/NA`/`/PA` actions against one aggregate action-entry budget before mutating, matching the reader and refusing chains larger than 65,536 entries.
- **PresSteps `/Prev` validation** (`#1780`): chain reading now rejects first-node `/Prev` entries and verifies direct `/Prev` dictionaries structurally equal the preceding node, in addition to indirect reference matching.

## [1.87.0] — 2026-12-30

This feature release adds ten additive capabilities across outline title colour, annotation border effects and rich text, FreeText default style and callout endings, ExtGState print state, caret symbols, embedded-file/document-part actions, form tab order and page presentation steps, with core, CLI and wasm parity where applicable.

### Added

- **Outline title colour** (`#1757`): parallel `StyledOutlineEntry`/`StyledOutlineItem` read models and `Document::styled_outlines()` expose `/C` RGB title colour (three finite values in 0..=1) alongside existing outline fields, refusing malformed colour arrays; `MutableDocument::set_outlines_styled` writes styled outline trees with optional `/C`, destinations, `/Next` action chains and children, validating everything before mutation. CLI `set-outlines` JSON accepts `colour` and `outlines --json` reports it; wasm outline authoring/read parity.
- **Annotation `/BE` border effect** (`#1758`): `AnnotationBorderEffect` and `Document::page_annotation_border_effects` read the Table 167 border effect dictionary (`/S` `S` or `C`, `/I` cloud intensity 0..=2); `MutableDocument::set_page_annotation_border_effect` and clear author or remove `/BE` atomically while preserving unrelated annotation keys. CLI `set-annotation-properties` and wasm accessors expose the effect.
- **Annotation `/RC` rich text** (`#1756`): `AnnotationRichText`/`Document::page_annotation_rich_text` read `/RC` from a text string or decoded stream with bounded text, refusing malformed shapes; `MutableDocument::set_page_annotation_rich_text` writes or clears bounded rich-text strings atomically. CLI `set-annotation-properties` and wasm expose rich text.
- **FreeText `/DS` default style** (`#1755`): `Document::free_text_default_styles` reads the bounded `/DS` CSS-style string on `/FreeText` annotations; `MutableDocument::set_free_text_default_style` sets or removes it while preserving `/DA`, `/Q`, `/IT`, `/CL` and unrelated keys.
- **Page ExtGState print state** (`#1760`): `ExtGStatePrintState` and `Document::page_ext_gstate_print_states` read `/Resources /ExtGState` print and colour-state entries `/OP`, `/op`, `/OPM`, `/RI`, `/TR`, `/TR2` and `/HT`, validating types/ranges and reporting transfer/halftone presence; `MutableDocument::set_page_ext_gstate_print_state`/clear author overprint, overprint mode and rendering intent while preserving existing transfer/halftone entries and unrelated state keys atomically.
- **Caret `/Sy` symbol** (`#1759`): `CaretAnnotation`/`Document::page_caret_annotations` read Caret annotations with their `/Sy` symbol (`P` or `None`, absent by default), and `MutableDocument::set_page_annotation_caret_symbol` sets/clears it on Caret targets atomically.
- **`/GoToE` and `/GoToDp` actions** (`#1763`): parallel extended action models read and author embedded-file Go-To actions (`/F` file spec, `/D` destination, `/NewWindow`, bounded `/T` target chains with `/R` parent/child and name/page selection) and PDF 2.0 document-part Go-To actions (`/Dp`), without changing existing exhaustive action enums; link/open/form-field readers and writers expose them.
- **Choice field `/TI` top visible option index** (`#1761`, semantics corrected in `#1765`): `Document::form_choice_top_indexes` reads `/TI` (Table 231: the first visible option of a choice field's scrollable list, default 0) from each choice field's own dictionary, ignoring non-choice fields and not inheriting from ancestors; `MutableDocument::set_choice_top_index` sets or removes it atomically on choice fields while preserving unrelated field keys. CLI `forms --json` reports `topIndex`, `set-field-metadata` accepts `--top-index`/`--clear-top-index`, and wasm exposes `formChoiceTopIndexes`/`setChoiceTopIndex`.
- **Page `/PresSteps` sub-page navigation** (`#1764`): `PresentationStep` and `Document::presentation_steps` read the Table 163 navigation-node chain (`/NA`, `/PA`, `/Next`, `/Prev`, `/Dur`) with cycle/depth/node caps and shared action budget; `MutableDocument::set_presentation_steps`/clear and `DocumentBuilder` counterparts write or remove the linked chain atomically.
- **FreeText `/LE` callout line ending** (`#1762`): `Document::free_text_callout_endings` reads the two-name `/LE` callout line ending pair for FreeText annotations using `LineEndings`; `MutableDocument::set_free_text_callout_line_endings`/clear author or remove it atomically while preserving callout points and unrelated keys.

## [1.86.1] — 2026-12-30

This maintenance patch fixes output-intent atomicity and destination-view argument handling, bounds shared-object amplification across actions, file specs, output-intent profile refs, info extras and form default resources, and removes repeated page, annotation and renderer allocations; it also shares the 16-hop indirect-reference resolver without changing output.

### Fixed

- **Roll back output-intent writes on object-number exhaustion** (`#1750`): `write_output_intents` runs inside `edit.atomic(...)`, so object-number exhaustion while adding a later profile stream restores `next_object`/exhaustion state, removes earlier streams and leaves the catalog untouched for `set_output_intents`, `set_output_intents_with_profile_refs` and profile-ref entries.
- **Reject non-finite and oversized destination view arguments** (`#1748`): `parse_view_arguments` refuses non-finite `Object::Real` values (such as oversized dotted literals parsing to infinity) with `Error::Malformed`, and unmodelled destination forms precheck trailing arguments against `MAX_UNKNOWN_VIEW_ARGUMENTS = 16` before collecting them; known forms keep their exact counts and null rules.
- **Precheck Info extras entry ceiling before building** (`#1749`): `dictionary_with_extras` validates standard fields, dates, `/Trapped`, custom entries and the 4096-entry ceiling before constructing a dictionary or mutating the document, returning the existing `Error::TooMany` for mutable and builder setters alike.
- **Detect cycles in AcroForm `/DR` alias chains** (`#1751`): `/DR` resolution tracks seen object ids and refuses cycles with `an indirect reference chain contains a cycle` while preserving the 32-hop depth limit, missing-object errors and malformed/null precedence.

### Performance

- **Share parsed annotation dictionaries and cap subtypes** (`#1741`): the document object cache holds `Arc<Object>` values and annotation readers reuse a bounded `AnnotationDictionary`, so repeated `/Annots` references to one large dictionary are shared instead of deep-cloned per entry; `/Subtype` names are capped with `caps::bytes` and oversize names return `Error::TooMany`. The cache remains `Send`, preserving document auto-trait compatibility.
- **Borrow prepress pages and cache page ids** (`#1742`): prepress readers borrow page dictionaries via `with_object`, clone only the requested `/BoxColorInfo`/`/SeparationInfo` entry, and resolve `/SeparationInfo /Pages` through a cached page id-to-index map built from borrowed pages; page 0 keeps first-page walk semantics without materializing the page or `/Resources`, and the id index clears with `set_page_limit`.
- **Borrow cached page content in renderer and wasm** (`#1743`): `Document::with_page_content` is now public and documented as the zero-copy counterpart of `page_content`; the renderer walk, wasm `pageContent` (one copy into the JS array) and `page_content_byte_count` read the borrowed cache instead of cloning content. `page_content` keeps its zero-extra-copy path for uncacheable/large single streams.
- **Probe image colour context once per draw** (`#1744`): a per-draw `ImageColourContext` reuses output-intent ids, `/Default*` presence and CMYK fallback across cache, remap, decode and paint decisions; all three default colour spaces are probed in one `/Resources /ColorSpace` pass, output-intent id resolution batches under one cache borrow, and inline `/ColorSpace` cloning is deferred until a remap is needed.
- **Borrow AcroForm `/DR` alias chains** (`#1751`): `ObjectSource::with_object` lets `/DR` resolution inspect shared large color-space arrays and font dictionaries in place instead of cloning them per alias, and dictionary entry caps are prechecked.

### Security

- **Bound aggregate action entries across bulk reads** (`#1745`): one `ACTION_AGGREGATE_MAX_ENTRIES = 65_536` budget is charged per occurrence across link, outline, catalog/page/annotation `/AA` and `/Next` traversal (steps, form `/Fields`/`/Hide` names, `/SetOCGState` changes); overflow returns `Error::TooMany { what: "action entries across a bulk read", limit: 65536 }`. Indirect `/Fields`/`/State`/`/T` arrays are preflighted before cloning.
- **Bound aggregate file-spec ID and text bytes** (`#1746`): file-spec detail reads share an 8 MiB `MAX_FILESPEC_BYTES` budget over copied `/ID`, text, `/FS` and `/RF` key bytes with checked addition; overflow returns `Error::TooMany { what: "the copied file specification bytes", limit }`. Shallow `Cow` resolution avoids cloning direct strings/arrays before length checks.
- **Bound output-intent profile-ref retention** (`#1747`): profile-ref reads enforce 65,536 aggregate colourant/URL entries and 8 MiB of conservative retained bytes with checked addition, precheck direct `/ColorantTable`/`/URLs`/`/OutputIntents` arrays before cloning, and `output_intent_profile_ref(index)` parses only the selected entry.
- **Cap oversized annotation `/Subtype` names** (`#1741`): subtype filtering applies `caps::bytes` instead of copying unbounded names.

### Clean code

- **Share the 16-hop indirect-reference resolver** (`#1740`): `indirect::resolve_chain_with_id` now backs `indirect::resolve_chain`, page inventory and annotation appearance resolution, preserving cycle-before-depth checks, exact error wording, null handling and id tracking.

## [1.86.0] — 2026-12-29

This feature release adds ten additive capabilities across destinations, annotation actions and appearances, watermarks, AcroForm default resources, Info extras, prepress metadata, file-spec details and output-intent profile references, with core, CLI and wasm parity where applicable.

### Added

- **Destination view-parameter detail** (`#1728`): `DestinationViewDetail`, `DestinationDetail`, `OutlineDestinationDetail` and `RemoteDestinationDetail` read every §12.3.2.2 explicit view form (`/XYZ`, `/Fit`, `/FitB`, `/FitH`, `/FitBH`, `/FitV`, `/FitBV`, `/FitR`) with exact form names, argument counts and null handling, refusing malformed counts/types without changing `Destination`/`DestinationKind`. `Document::{named_destination_detail, outline_destinations_detail, link_destinations_detail*, link_remote_destinations_detail*, open_action_destination_detail, open_action_remote_destination_detail}` expose views; CLI `destinations`/`outlines`/`links`/`open-action --json` and wasm accessors add a `view` object.
- **Annotation `/AA` additional actions** (`#1726`): `AnnotationAdditionalActions` reads `/E`, `/X`, `/D`, `/U`, `/Fo`, `/Bl` with existing action validation; `Document::page_annotation_additional_actions` returns per-annotation optional actions; `MutableDocument::set_page_annotation_additional_actions`/`clear_page_annotation_additional_actions` update/remove `/AA` atomically, preserve unrelated keys and refuse non-annotation targets, non-widget `/Fo`/`/Bl`, and unsupported/malformed/oversized actions. CLI `set-annotation-properties` accepts `additionalActions`; wasm adds `pageAnnotationAdditionalActions`/`setAnnotationAdditionalActions`.
- **Annotation `/AP /R` rollover and `/AP /D` down appearances** (`#1725`): documented `AppearanceRole { Normal, Rollover, Down }` and `Document::page_annotation_appearance_role` resolve `/AP` streams or `/AS` state dictionaries with the same missing-state/malformed/`/BBox`/`/Matrix` rules as normal; `page_annotation_appearance` delegates to Normal unchanged. CLI `annotations --extract-appearance` gains `--role normal|rollover|down`; wasm adds `pageAnnotationAppearanceRole`.
- **Action `/Next` chains** (`#1727`): `ActionStep`/`LinkActionStep`/`OutlineActionStepNode` read single-dictionary or array `/Next` chains on open/field/link/outline actions with 16-depth, 4,096-entry, cycle and malformed-shape refusals; authoring covers link, field, open and outline chains plus `DocumentBuilder` outlines, validating before mutation. CLI/wasm action JSON exposes and accepts `next`.
- **AcroForm `/DR` default resources** (`#1731`): `FormDefaultResources`/`FormFontResource` and `Document::form_default_resources` read `/DR /Font` aliases and colour-space names with caps/malformed/duplicate refusals; `MutableDocument`/`DocumentBuilder` set/remove font aliases preserving unrelated resources, and authored aliases resolve in generated `/DA` appearances (encrypted builder verified). CLI `forms --defaults` and wasm `formDefaultResources`/setter/remover provide parity.
- **Info `/Trapped` and custom string entries** (`#1729`): `InfoExtras`/`InfoTrapped` and `Document::info_extras`/`info_trapped` read `/Trapped` (`True`/`False`/`Unknown`, closed) and custom text entries with 4,096-entry/byte caps; `MutableDocument`/`DocumentBuilder` setters and removal preserve standard fields/extras (including `set_info_fields`) and round-trip encrypted documents. CLI `info --json`/`set-info` and wasm `infoExtras`/setters expose them.
- **Watermark annotations** (`#1732`): `WatermarkAnnotation`/`WatermarkProperties` and `Document::watermark_annotations` read `/Subtype /Watermark` with `/FixedPrint` matrix/H/V defaults, rect, id and `/AP` presence, refusing malformed/non-finite values; `MutableDocument::add_watermark_annotation` writes `/Subtype /Watermark`, `/Rect`, `/FixedPrint`, `/CA` and a generated `/AP /N` text appearance atomically. CLI adds `add-annotation --kind watermark` and `watermark-annotations`; wasm adds `watermarkAnnotations`/`addWatermarkAnnotation`.
- **Page prepress `/BoxColorInfo` and `/SeparationInfo`** (`#1733`): `BoxColorInfo`/`BoxStyle`/`SeparationInfo` and `Document::page_box_color_info`/`page_separation_info` read Table 396 box colours/dash and Table 400 separation info with finite/length/page-ref/cap refusals; `MutableDocument`/`DocumentBuilder` set/clear validate before mutation, preserve unrelated page keys and clear atomically. CLI `pages --json` and wasm read/set/clear bindings expose both.
- **Complete file-specification details** (`#1734`): `FileSpecDetails`/`RelatedFileSpec` and `Document::{file_spec_detail, embedded_file_details, associated_file_details}` read `/FS`, `/F`, `/UF`, `/DOS`, `/Mac`, `/Unix`, `/ID` (two bounded strings), `/V` boolean and bounded `/RF` related specs with target ids and malformed type/length refusals without changing `EmbeddedFile`/`AssociatedFile`; `MutableDocument` setters validate before mutation and atomically replace `/FS`/`/ID`/`/V`/`/RF`, preserving `/EF`, `/Desc`, `/AFRelationship` and filenames.
- **Output-intent external profile references** (`#1735`): `OutputIntentProfileRef`/`OutputIntentProfileRefEntry` and `Document::{output_intent_profile_refs, output_intent_profile_ref}` read Table 402 `/CheckSum`, `/ICCVersion`, `/ProfileCS`, `/ProfileName`, `/ColorantTable` and RFC 3986 `/URLs` entries with 4,096-entry caps, fixed checksum/version checks and malformed/shape/URL refusals; `MutableDocument`/`DocumentBuilder` set/clear preserve unrelated output-intent keys (including `/DestOutputProfile`) and validate before mutation; CLI `intents --json` exposes `profileRef`; PDF/A-4 validation still reports the forbidden key.

## [1.85.1] — 2026-12-29

This maintenance patch fixes annotation flattening/appearance and indirect-reference correctness, bounds three crafted-input paths, and removes repeated search, attachment and popup allocations; it also consolidates form field target lookup without changing output.

### Fixed

- **Leave `/AS` misses unflattened** (`#1711`): when an annotation has a name `/AS` that is absent from its `/AP /N` state dictionary, flattening previously fell back to the first state and baked a synthetic appearance; it now selects no appearance and leaves the annotation in `/Annots`, matching the renderer and `page_annotation_appearance` (`annotation-missing-state.pdf` pins count 2 and byte-identical pixels).
- **Require exact finite appearance `/Matrix` and `/BBox`** (`#1713`): `AnnotationAppearance` now treats `/Matrix` as identity unless it is exactly six finite numbers and `/BBox` as `None` unless exactly four finite numbers, matching the documented malformed fallback instead of zero-filling or accepting extra entries.
- **Follow bounded indirect chains in permissions and metadata** (`#1714`): catalog `/Perms` and entries, page/catalog `/Metadata` and metadata presence now follow bounded indirect-reference chains (16-hop cap, cycle/depth refusals, terminal null -> None) instead of stopping after one hop, matching other readers.
- **Reject non-finite annotation geometry and opacity** (`#1712`): annotation readers now return `Error::Malformed` for non-finite `/Rect`, `/QuadPoints`, `/C`, `/IC`, `/CL` and `/CA` values (including oversized dotted literals) instead of returning infinity; valid range/absent behavior is unchanged.

### Performance

- **Avoid ASCII search lowercase allocations** (`#1715`): ASCII `search`/`search_matches` scan original bytes case-insensitively instead of allocating a lowercased `String` per line; non-ASCII folding/origin mapping and advance semantics are unchanged. Counting probe (release, temporary, identical result hashes): `book.pdf` `search("the")` **157→135 allocations / 81,417→80,161 bytes**, `search_matches("the")` **285→263 / 124,073→122,817** and 0.0383→0.0313 ms; `search("PDF")` **131→109 / 75,599→74,343** and 0.0165→0.0149 ms; `search_matches("PDF")` **246→224 / 106,303→105,047** and 0.0229→0.0204 ms; `text.pdf` drops 4 allocations/call.
- **Resolve attachment Filespec and stream once** (`#1721`): `verify_attachment`/`attachment_parameters` resolve the named filespec and stream id once, borrow dictionary metadata via `with_object`, and hash unfiltered cleartext directly from the cache via bounded `stream_data_with_limit`/`visit_stream_data` without cloning the encoded payload; `embedded_file_data` decodes indirect `/EF` entries by id. Probe on an 8 MiB attachment (Apple M3 release, temporary): raw **25,169,398 → 1,519 allocated bytes**, 21.25→20.31 ms; Flate **34,070,866 → 17,288,755 bytes**, 21.77→21.23 ms; integrity output identical.
- **Index popup links with a `BTreeMap`** (`#1719`): `page_annotation_popups` builds one first-occurrence annotation id map per call and uses `get` instead of linear scans per link. Release probe on 4,096 linked popups (temporary): median minimum **6.15 → 2.59 ms** (5-run range 16.42–6.15 → 11.19–2.59), identical result hash `bd71b5d4861f5000`.

### Security

- **Bound annotation `/AF` name-tree entries** (`#1716`): annotation `/AF` name-tree walks charge an aggregate 65,536-entry budget across node dictionaries, `/Names` and `/Kids`, return documented `Error::TooMany { what: "name tree entries", limit: 65536 }` on overflow, and borrow child node `/Names`/`/Kids` through a `with_object`-style source instead of cloning full child dictionaries; repeated shared child references can no longer amplify memory.
- **Cap aggregate page viewport entries** (`#1718`): page `/VP` reads enforce a 65,536-entry aggregate per page across viewports for `/PtData`, `/Measure` and geospatial bounds/points/numbers, preflighting indirect measures/PtData via `with_object` before cloning; authoring and wasm viewport conversion enforce the same aggregate cap while retaining per-viewport 4,096 caps.
- **Bound form `/CO` before copying** (`#1717`): `form_calculation_order` checks direct `/CO` length before cloning and length-checks indirect references under `with_object` before copying the bounded array, preserving the 4096 limit and error text.

### Clean code

- **Consolidate form field write-target lookup** (`#1720`): one crate-private `forms::field_write_id(field, widget_index)` shares field write-id lookup, first indirect-widget fallback and exact widget-index/inline errors across form authoring, field actions, widget appearance and the read-side action helper; traversal order, errors, borrows and public APIs unchanged.

## [1.85.0] — 2026-12-29

This feature release adds twelve additive annotation, form, metadata, attachment, viewport and catalog capabilities with core, CLI and wasm parity, plus two measured performance improvements and a behavior-preserving page-lookup consolidation.

### Added

- **Line annotation geometry and caption properties** (`#1698`): `LineAnnotation`, `LineAnnotationProperties`, `LINE_CAPTION_POSITIONS` and `Document::page_line_annotations` read `/L` endpoints and Table 178 options (`/LL`, `/LLE`, `/LLO`, `/Cap`, `/CP`, `/CO`), refusing malformed shapes, non-finite numbers, unknown caption positions, negative `/LLE`/`/LLO` and `/LLE` without `/LL`; `MutableDocument::set_page_annotation_line_properties` updates/clears line options atomically while preserving unrelated keys and refusing non-Line targets. CLI `set-annotation-properties` accepts `line` JSON; wasm adds `pageLineAnnotations`/`setLineAnnotationProperties`.
- **Annotation normal appearance extraction** (`#1700`): `AnnotationAppearance` and `Document::page_annotation_appearance` resolve one annotation's `/AP /N` direct stream or `/AS`-selected state dictionary, decode through `Document::stream_data`, and return state, stream id, normalised BBox, Matrix (identity when absent/malformed) and bytes; malformed `/AP`/indices are refused. CLI adds `annotations --extract-appearance`; wasm adds `pageAnnotationAppearance`.
- **Annotation `/AF` associated files** (`#1699`): `Document::page_annotation_associated_files` reads annotation `/AF` arrays or bounded name trees into `AssociatedFile` (4,096 entries, 65,536 name-tree nodes); `MutableDocument::attach_file_to_annotation`/`remove_annotation_attachment` update annotation `/AF` atomically, refuse non-annotation/duplicate/full/missing cases, prune empty arrays and preserve unrelated keys. CLI adds `attach --page --annotation` and `remove-annotation-attachment`; wasm adds attach/remove/read/data bindings.
- **Attachment `/Params` size and checksum verification** (`#1694`): `AttachmentIntegrity` and `Document::verify_attachment(name)` decode the embedded file, compute size and MD5 via `src/md5.rs`, compare against `/Params /Size` and `/CheckSum` when present, return `None` when absent and propagate malformed `/Params`/stream errors. CLI adds `attachments --verify <name>`; wasm adds `verifyAttachment`.
- **Structured page `/Metadata` fields** (`#1697`): `Document::page_metadata_fields` and `page_metadata_extras` parse page-level XMP through the catalog `metadata::parse`/`parse_extras` bounded parser, returning `None` when absent and matching catalog refusal behavior. CLI `page-metadata --fields` emits catalog-compatible structured text/JSON; wasm adds `pageMetadataFields`.
- **Popup annotation creation** (`#1702`): `MutableDocument::add_popup_annotation` atomically creates `/Subtype /Popup` with `/Rect`, `/Open`, `/Parent` and reciprocal parent `/Popup`, validating page/index, finite positive rect, indirect non-popup parent with no existing `/Popup`, and rolling back refusals. CLI adds `add-annotation --kind popup --parent [--open]`; wasm adds `addPopupAnnotation`.
- **Redact annotation details** (`#1701`): `RedactAnnotation` and `Document::redact_annotations` read `/OverlayText`, `/DA`, `/Q`, `/IC` and `/Repeat`; `RedactProperties` and `MutableDocument::set_redact_annotation` validate all fields first, preserve unrelated keys, clear absent entries and update atomically, refusing non-Redact targets. CLI `set-annotation-details` accepts `redact`; wasm adds `redactAnnotations`/`setRedactAnnotation`.
- **Annotation `/AS` appearance state** (`#1703`): `Document::page_annotation_appearance_states` reads `/AS` names (absent/null as `None`, non-name refused); `MutableDocument::set_page_annotation_appearance_state` selects a stream entry of `/AP /N` state dictionaries or clears `/AS`, refusing direct-stream `/N`, missing `/AP`, unknown/non-stream states, invalid names and indices atomically. CLI exposes `appearanceState`; wasm adds `pageAnnotationAppearanceStates`/`setAnnotationAppearanceState`.
- **Annotation `/CreationDate`** (`#1695`): `Document::page_annotation_creation_dates` reads parsed `PdfDate` values (missing/malformed as `None`); `MutableDocument::set_page_annotation_creation_date` reuses `/M` validation and the 64-byte cap, clears by removing the key and leaves `/M` untouched. CLI adds `add-annotation --created`/`set-annotation-properties creationDate`; wasm adds `pageAnnotationCreationDates`/`setAnnotationCreationDate`.
- **AcroForm settings read** (`#1693`): `Document::form_need_appearances` returns false when absent/null and refuses non-boolean; `Document::form_signature_flags` returns 0 when absent/null, validates 0..=3 like the setter and refuses non-integer/out-of-range values. CLI `forms --settings` adds text/JSON output; wasm adds `formNeedAppearances`/`formSignatureFlags`.
- **Page viewports `/VP`** (`#1705`): `Viewport` and `Document::page_viewports` read Table 265 entries with normalised finite BBox, `/Name`, rectilinear `/Measure`, `/GEO` geospatial and opaque preserved `/PtData`, bounded to 4,096 entries; `MutableDocument`/`DocumentBuilder` set/clear validate first, reuse measure/geospatial writers, preserve unrelated keys and clear atomically. CLI adds `page-viewports`/`set-page-viewports`/`clear-page-viewports`; wasm adds matching read/set/clear bindings on `PdfDocument`/`PdfBuilder`.
- **Catalog `/Perms` permissions dictionary read model** (`#1704`): `CatalogPermissions` and `Document::catalog_permissions` expose raw `/DocMDP`, `/UR3`, `/UR`, `/CR` direct dictionaries or indirect references, return `None` when absent/null, and refuse non-dictionary `/Perms`, malformed entries and >4,096 entries. CLI `info --json` adds `catalogPermissions`; wasm adds `catalogPermissions`.

### Performance

- **Skip ASCII search origin allocations** (`#1706`): `for_each_match` searches ASCII lines and reports byte offsets directly instead of building an identity `Vec<usize>` origin per line; non-ASCII folding/origin mapping is unchanged. Temporary counting probe (deleted): `book.pdf` `search("PDF")` **152→130 allocations / 85,639→75,591 bytes**, `search_matches("PDF")` **267→245 / 116,343→106,295**; `text.pdf` `search_matches("PDF")` **53→49 / 6,209→5,841**; release timing ~27.5→24.2 µs and ~31.5→28.9 µs with identical result hashes.
- **Borrow renderer content operators** (`#1708`): adds documented `pdf2::Parser::next_content_token() -> ContentToken<'_>` (`Operator`, `Eof`, `Operand`, `Buffered`), delegates `next_content_item` to it, and dispatches borrowed operators in `walk_operators.rs` with the exact buffered fallback, removing a `Vec<u8>` allocation per operator. Temporary counting-allocator probe (deleted, Apple M3 release, 11-sample median): `paths.pdf` **469→424 allocations**, 0.226→0.215 ms; `text.pdf` **503→481 allocations**, 2.208→2.049 ms; `book.pdf` 1020→973 allocations with timing within noise; RGBA hashes identical (`7f9423b9967c3eb6`, `12bfcdc48ed8d9c4`, `5f09af468ca0027a`).

### Changed

- **Shared page-index lookup and error handling** (`#1707`): removes redundant `ObjectSource for Document` overrides, adds a crate-private `Document::with_page` preserving exact `"page tree has no pages"` / `"page index is past the last page"` errors, and reroutes page/geoproperties/measure/navigate/piece/transparency/page-metadata accessors through it (also avoiding a page-vector clone in page metadata). Public API and behavior unchanged.

## [1.84.1] — 2026-12-29

This maintenance patch fixes encryption, optional-content and URI fragment correctness, bounds three untrusted-input paths, and removes repeated report and page-accessor allocations; page-property readers and report merging were also consolidated without changing output.

### Fixed

- **Honour `/EFF` in identity crypt-filter shortcuts** (`#1681`): `/V 4` and `/V 5` took an all-`Identity` shortcut when `/StmF`/`/StrF` were identity, ignoring `/EFF` and skipping password verification. Embedded-file streams with `/EFF /StdCF` (`AESV2`/`AESV3`) now decrypt correctly with the password and reject wrong passwords; generated `crypt-eff-r4.pdf`/`crypt-eff-r6.pdf` fixtures cover embedded plaintext round-trip, cipher reporting, identity streams/strings and wrong-password rejection, with corpus/test/bench/demo callers supplying the attachment-only corpus password.
- **Prune removed optional-content groups from layouts** (`#1685`): removing a group from `/OCGs` and `/D`/`/Configs` `/ON`/`/OFF` left it in `/Order`, `/RBGroups` and `/Locked`, so the saved document failed its own layout reader. Removal now recursively strips nested `/Order`, empties `/RBGroups` and `/Locked` in `/D` and named configurations while preserving indirect configs and unrelated keys; tests cover nested orders, singleton radio groups and removal without layout.
- **Split URI named destinations at `&`** (`#1684`): `#nameddest=Intro&zoom=100`, `#dest=Intro&view=Fit` and bare `#Intro&zoom=100` previously looked up the whole trailing parameter string. Fragments now split at `&` before prefix stripping and only the first parameter value is percent-decoded (so `A%26B` still resolves `A&B`); `page=` and parameter-only fragments keep prior behavior.

### Performance

- **Avoid repeated renderer report allocations** (`#1679`): `Report::note` borrowed valid UTF-8 with `get_mut` and allocated only for a missing key; `Report::merge` replaced four child-report merge loops with one lookup per distinct operator. Counting-allocator probe on macOS arm64 Apple M3 (release, median of 7 warm renders): 50,000 unknown `Zz` page **100,036 → 50,037 allocations**, **353,354 → 253,356 bytes**, 4.616 → 3.606 ms; transparency-group 50,000-op report **250,061 → 150,063 allocations**, **657,263 → 457,267 bytes**, 6.000 → 4.514 ms; pixel hash `f88c9322f765c645` unchanged and report counts/Display identical. 95 focused renderer tests pass.
- **Borrow cached wasm pages in accessors** (`#1680`): `pageSize`/`pageRotation`/`pageBoxes`/`pageContentCount`/`pageAt`/`pagesAt` and related accessors use `Document::with_pages` helpers instead of deep-cloning `Page`/`Resources`. Node probe on macOS arm64 Apple M3 (release wasm32, `pattern-text.pdf`, 2000 calls × 9 trials, median ms): `pageSize(0)` **2.0328 → 0.2791**, `pageRotation(0)` **1.6485 → 0.0534**, `pageContentCount(0)` **1.6431 → 0.0510**, `pagesAt` **8.1876 → 0.3216**, `pageAt` **7.8714 → 0.0548**, `pagesAtLoop` **65.5788 → 2.1601**, `pageAtLoop` **63.9751 → 0.3092**; all accessor outputs and error strings matched byte-for-byte. The wasm ceilings stepped from 3580/3730 KiB to **3600/3730 KiB** in `#1680` after CI measured 3,670,938 B npm, and then to **3610/3750 KiB** in `#1688` after CI measured 3,681,191 B npm and 3,821,882 B demo gzip.
- **Borrow solid-dash stroke polylines** (`#1686`): solid default-dash strokes skipped `dash_polyline`'s per-polyline copies (`polyline.to_vec()`), passing flattened polylines straight to `stroke_outline`; dashed patterns/budget/geometry unchanged. Counting probe on macOS arm64 Apple M3 (release, 7 warm renders): 50,000 solid subpaths **400,084 → 300,069 allocations** (per-render 350,042 → 250,041), **36,574,713 → 30,629,081 bytes**, pixel hash `06e82dea46fa8a25` unchanged; 50,000-segment path **23,026,273 → 22,226,137 bytes**, hash `44a12e6b0dff7925`; dashed long path allocations/bytes/hash unchanged. Timing stayed within noise.

- **Avoid cross-reference lookups on cached object fetches** (`#1689`): the generation canonicalisation used raw-id cache hits first (stale generations fall back to canonical), removed duplicate canonicalisation from `ensure_cached` and `node_summary`, and binary-searches a sorted `(number, generation)` table built once from the active xref instead of a BTreeMap lookup per fetch. Benchmark (macOS arm64 Apple M3, `pdf2-bench --check`, two runs): `pages-1000.pages_s` **584,642 → 673,763–679,656** (baseline 703,980; gate floor 633,582), `read_mb_s` **50.0 → 56.7–56.9** (baseline 58.4), `text_pages_s` **508,238 → 536,109–556,765** (baseline 569,168); allocations unchanged apart from one small table per document open. The smoke ceilings stepped to 530/540 KiB browser/WASI after CI measured 537,084 B / 548,020 B gzip.

### Security

- **Bound renderer CID width tables** (`#1682`): `/W`, `/W2` and `/DW2` now borrow direct arrays, resolve indirect top-level arrays once via `with_object`, cap top-level entries at 4,096 and nested/aggregate width values at 65,536 with `checked_add`, and resolve scalars without cloning whole objects; `/CIDToGIDMap` is capped at 65,536 entries before conversion. Oversized/malformed shapes return `Error::TooMany`/`Error::Malformed`; 118 focused CID/CJK/golden tests and two oracle calibration CID pages pass.
- **Canonicalise object cache generations** (`#1683`): cache identity now comes from the xref record (recorded generation for InUse/Free, 0 for Compressed), so stale references `5 0 R`..`5 65535 R` resolve permissively to one cached object and one page-tree node instead of parsing/caching 65,536 copies; encryption and `Page.id` use the canonical id. New tests pin shared entry and one-page generation variants.
- **Bound recovery object-stream decode budget** (`#1687`): recovery `register_object_stream_contents` now shares one 256 MiB decode budget across all `/Type /ObjStm` streams (remaining bytes passed to `decode_chain_with_limit`, decoded output subtracted, stop once spent/fit fails), skipping `/N <= 0` and impossible `/First` streams before decoding; normal object-stream loading is unchanged. Unit tests cover shared-budget cutoff, `/N 0` and impossible `/First`.

### Clean code

- **Borrow page properties** (`#1688`): `src/page_props.rs` scalar page helpers read through `Document::with_page`/`with_pages` instead of cloning `Page`/`Resources` per call, preserving exact lookup errors; report merging and wasm page lookup also share helpers. No output or API changes.

## [1.84.0] — 2026-12-29

This feature release expands rendering, inspection, authoring and action coverage across the library, CLI and wasm, and cuts wasm search and renderer resource-allocation costs measured below.

### Added

- **Inline JPX and JBIG2 images** (`#1664`): inline `/JPXDecode` and `/JBIG2Decode` payloads now use the existing decoders behind the `jpx`/`jbig2` features; `EI` scanning validates codec completion (JPEG EOI, JPX EOC, JBIG2 segment parse) and malformed/truncated payloads report `BI` without failing the page. Feature-off and unknown filters keep `BI:filter`. Pinned by `crates/pdf2-render/tests/inline_images.rs` against `bug_jpx.pdf` and `bitmap-composite-and-xnor.pdf` plus embedded `EI`-like payload bytes.
- **FDF form-data export and import** (`#1663`): `FormData::to_fdf`/`from_fdf` implement a bounded FDF 1.2 subset with `/T`, `/FT`, `/V`, `/DV`, `/Opt` and `/I`, escaping and PDFDoc/UTF-16BE text, caps (65,536 fields, 4,096 options, 4,096-byte text, 16 MiB input) and atomic refusals. CLI `export-form-data`/`import-form-data --format fdf` and wasm `exportFormDataFdf`/`importFormDataFdf` expose it; JSON remains the default. Core (9), CLI (4) and wasm runtime tests cover round trips and errors.
- **Image-page authoring** (`#1665`): `ImageFormat` (`Rgb8`, `Gray8`, `Jpeg`), `ImagePage` and `DocumentBuilder::add_image_page` / `MutableDocument::add_image_page` append a page with one image XObject, Flate-compressed RGB/Gray samples or unchanged `/DCTDecode` JPEG bytes, optional placement rectangle and pre-mutation validation. CLI `add-image-page` and wasm builder/document bindings mirror it; core (8), renderer pixel (3) and CLI (4) tests cover the formats and refusals.
- **Annotation `/Measure` authoring** (`#1666`): `Document::annotation_measure`/`annotation_geospatial` read annotation measure objects; `MutableDocument::set_page_annotation_measure`, `set_page_annotation_geospatial` and `clear_page_annotation_measure` reuse the page builders while preserving page measures and unrelated annotation keys. CLI `set-annotation-details` JSON accepts `measure`/`geospatial`; wasm exposes readers/setters; new core and CLI tests pin round trips and atomic refusals.
- **Document encryption-handler details** (`#1667`): `EncryptionInfo` and `Document::encryption_info()` expose version/revision, key length, `/EncryptMetadata`, string/stream/embedded cipher names and crypt-filter names without key material. CLI `info --json` gains an `encryption` object and wasm adds `encryptionInfo()`; 43 core and 37 CLI tests cover plain, RC4/AES, R6, crypt filters and builder-encrypted documents.
- **Optional-content group `/Usage`** (`#1668`): `OptionalContentUsage`, its state enum and `OptionalContentCreatorInfo` model View/Print/Export states plus creator/language/page-element metadata; read/set APIs preserve other group keys and refuse undeclared groups or malformed values. CLI `layers` and `set-optional-content-group-usage`, wasm `layers`/`setOptionalContentGroupUsage`, renderer visibility and atomic tests cover it (18 core, 4 CLI, renderer pixels, wasm).
- **MacExpertEncoding** (`#1671`): complete 256-entry Annex D.4 table (165 defined codes) with 145 expert Adobe Glyph List names, `Encoding::mac_expert()` and named selection for extraction and rendering, pinned by inline extraction and traced-render comparisons against equivalent WinAnsi/`/Differences` glyphs.
- **Optional-content configuration layout** (`#1669`): `OptionalContentLayout`, `OcOrderEntry` and `OptionalContentListMode` add bounded recursive `/Order`, `/RBGroups`, `/ListMode` and `/Locked` read/write for named `/Configs` and `/D`, preserving other fields/visibility and refusing undeclared ids, duplicates, overlaps and limits atomically; CLI and wasm expose the layout fields with core/CLI/wasm tests.
- **Embedded font-program extraction** (`#1673`): `Document::page_font_program` returns decoded `/FontFile`, `/FontFile2` or `/FontFile3` bytes for simple and composite descendant fonts with decoded limits and malformed refusals; CLI `fonts --extract` and wasm `pageFontProgram` expose it. Core (3+6) and CLI (3+5) tests cover magic bytes, missing/unembedded fonts and caps.
- **Page thumbnails** (`#1672`): `PageThumbnail` and `Document::page_thumbnail` read metadata and extract payloads; `MutableDocument`/`DocumentBuilder` set or clear Flate `/DeviceRGB` 8-bit `/Thumb` streams; CLI `page-thumbnail`/`set-page-thumbnail`/`clear-page-thumbnail` and wasm methods mirror them. Five core and three CLI tests cover read/author/clear/refusals; the linearized-writer `/Thumb` refusal remains explicit.
- **Page image data extraction** (`#1674`): `Document::page_image_data` returns `ImageData` in `page_images` order, decoding generic filters/predictors and inline payload ranges while keeping terminal DCT/JPX/JBIG2/CCITT payloads encoded; CLI `images --extract` and wasm `pageImageData` expose it. Core (9) and CLI (6) tests plus wasm checks cover inline and XObject cases, indices and caps.
- **Text-annotation icon and open state** (`#1675`): `TextAnnotationState` validates standard icons, `Document::page_text_annotation_states` reads `/Name`/`/Open`, and `MutableDocument::set_text_annotation_state` preserves contents/geometry/appearance atomically; CLI `add-annotation --icon/--open` and `set-annotation-properties` `textState`, plus wasm methods, are covered by core (4), CLI (11) and wasm tests.
- **`/GoToE` and `/GoToDp` actions** (`#1676`): the shared action model gains embedded-file targets with bounded `/T` chains (64 levels, cycles/refs validated) and document-part destinations with typed `/DPart` checks; complete `/OpenAction`/`/AA` detail readers/writers and CLI JSON/wasm authoring cover links, fields, outlines and additional actions, with new read/authoring/CLI/wasm suites.

### Performance

- **Cache wasm search results for `search`/`searchTexts`** (`#1661`): `PdfDocument` keeps one-entry `Rc` caches for `search(needle)` (shared by `search`/`searchTexts`) and `search_matches(needle)` (shared by `searchMatches`/`searchMatchDetails`), errors uncached. Measured on macOS arm64 Apple M3 with the release wasm package and a Node probe (warmup + 7 repetitions, median paired call): `book.pdf` `"the"` **0.118 → 0.011 ms**, no-match **0.104 → 0.002 ms**, `text.pdf` `"line"` **0.020 → 0.002 ms**, no-match **0.016 → 0.001 ms**; outputs byte-identical (hash `44311c201ff28d9aba6e8b96a0e4c2f3f57640b9e9a0bcec3ee1c0afcd83e406`). npm gzip `3,554,365` (+370), demo `3,689,536` (−2,437), budgets unchanged.
- **Borrow renderer resource sub-dictionaries per operator** (`#1662`): `cs`/`gs`/`scn`/`sh` stop cloning whole `/ColorSpace`, `/ExtGState`, `/Pattern` and `/Shading` dictionaries/entries through shared borrowed helpers; report notes, fallback/malformed behavior and pixels are unchanged. Counting-allocator probe on macOS arm64 Apple M3 (release, 100-entry dictionaries, 7 timed renders): 5,000-op `cs` **3,052,676 → 27,676 allocations** and **49.613 → 2.897 ms**; `gs` **1,547,676 → 17,676** and **25.905 → 1.715 ms**; pattern **7,272,676 → 182,676** and **258.766 → 6.656 ms**; shading **5,202,676 → 157,676** and **177.291 → 6.101 ms**; combined 20,000 ops **17,052,676 → 362,676 allocations**, **423.460 → 15.222 ms**, RGBA hash `f75519b396cfdd7b` unchanged. Indirect-resource variants matched output hashes; renderer/golden/oracle checks pass.

### Clean code

- Removed stale `#[allow(dead_code)]` suppressions/dummy code (`#1670`), refreshed cached page-limit docs, shared page-label rule loading and search match folding/slicing with exact output preserved; 234 lib and 113 focused tests pass.

## [1.83.1] — 2026-12-27

This maintenance patch fixes annotation flattening, xref-stream and page-import correctness, bounds three untrusted-input paths, and removes wasm spans and font-resource lookup allocations without adding features or changing the public API.

### Fixed

- **Flattening uses the first recognised blend mode** (`#1649`): annotation flattening read only the first `/BM` array entry, so `tests/fixtures/annotation-bm-array.pdf` (`/BM [/Bogus /Multiply]`) baked cyan over the yellow page instead of green. `annotation_blend` now scans the array in order, resolves indirect entries, recognises `/Normal` and `/Compatible` (mapped to Normal), and matches the renderer (`crates/pdf2-render/tests/annotation_authoring.rs`: before-fix cyan vs after-fix green, indirect entries, stop-at-Normal and unknown fallback; pixel-identical canvases before/after flattening).
- **Unknown xref-stream entry types resolve to null** (`#1651`): cross-reference stream rows whose type is not 0/1/2 were rejected as malformed, triggering repair/fallback instead of ISO 32000-2 Table 18's null-object rule. Unknown types now map to the free/null entry convention: opening succeeds with `!repaired()`, the object resolves as `Object::Null`, and `contains_object` is false (`tests/xref_streams.rs` inline xref-stream PDF plus `src/document.rs` type 0/1/2/3 unit test; xref and document suites pass).
- **Imported pages materialise effective geometry** (`#1654`): `MutableDocument::import_page` omitted `/CropBox` when equal to `/MediaBox` and `/Rotate` when zero, letting the target page tree's inherited `/Rotate 90` or non-default `/CropBox` override the source page. It now writes effective `/CropBox` when absent and always writes `/Rotate`, satisfying the materialisation contract and ISO 32000-2 §7.7.3.3/Table 30 (`crates/pdf2-render/tests/import_page_geometry.rs` failed before with rotate 90 and now asserts rotate 0, crop == media, matching canvas dimensions and pixels).

### Performance

- **Cache wasm page spans for `spanTexts`** (`#1650`): `spans()` and `spanTexts()` both cloned the page and re-ran text extraction; `PdfDocument` now keeps a bounded one-entry `Rc<Vec<TextSpan>>` cache keyed by page index, shared by `spans`, `spanTexts` and `spanDetails`, with errors uncached. Measured on macOS 26.6.2 arm64 (Apple M3; Node 26.15.1; release wasm32 + wasm-bindgen nodejs; `tests/fixtures/text.pdf`; 200 warmup pairs then 7 repetitions of N=5000 `doc.spans(0); doc.spanTexts(0);` pairs): median **35.730 ms → 5.766 ms** total per 5000 pairs, **0.007146 → 0.001153 ms/pair** (~6.2× faster, −83.9%); confirmation at N=1000 was 7.552 → 1.390 ms median (5.4×). Outputs and errors matched before/after on `text.pdf` and `book.pdf`; wasm package checks pass (npm 3,559,831 gzip within 3,624,960; demo 3,701,252 within 3,778,560).
- **Borrow renderer font resources per `Tf`** (`#1652`): renderer `load_font` cloned the whole `/Font` resource dictionary and font entry on every `Tf` (and direct font dictionaries, descriptors, arrays and names again). Direct `/Font` dictionaries now borrow the named entry, indirect ones clone only the entry via `with_object`, and `font_entry_object` borrows direct entries; font caching, report notes, malformed resolution and rendering output are unchanged. On macOS 26.6.2 arm64 (Apple M3; `cargo run --release -p pdf2-bench -- --runs 7 --json`; 5 interleaved clean/patched pairs medians): render wall medians moved fixtures **32,863.7 → 33,390.8 pages/s (+1.6%)**, pages-100 **77,879.1 → 79,456.7 (+2.0%)**, pages-200 **75,365.9 → 77,489.3 (+2.8%)**, pages-1000 **69,446.8 → 71,147.7 (+2.5%)**, within observation noise, so no wall speedup is claimed. A deterministic counting-allocator probe (500 `Tf` calls on one page; temporary test removed before commit) measures **51,689 → 1,185 allocations** with a 100-entry indirect `/Font` resource and **25,610 → 2,610 allocations** for an inline direct font dictionary; full renderer suites pass.
- **Borrow direct fonts during text extraction** (`#1653`): text extraction copied direct `/Font` dictionaries and inline font entries per `Tf`. Direct maps and inline font dictionaries are now classified and simple fonts parsed in place; indirect fonts retain the document font cache and Type0/Type3/ToUnicode/indirect-field cases keep the owned reader. Measured on macOS 26.6.2 arm64 (Apple M3; paired clean/patched release builds, 7 runs; `PDF2_CORPUS=…/corpus/tier-a cargo run --release -q -p pdf2-bench -- --runs 7 --json`): `fixtures.allocations` **28,169 → 28,124** and `fixtures.alloc_bytes` **3,808,303 → 3,806,563**; pages-1000 and corpus allocation counts/bytes unchanged; `fixtures.text_pages_s` 282,122 → 278,850, pages-1000 550,668 → 559,697 and corpus 31,887 → 32,260 within noise; extracted text hash over 434 fixture/corpus pages is identical (`5dbd522d1b8d6870`).

### Security

- **Bound aggregate text-extraction growth** (`#1657`): line count was capped but total text bytes, characters, glyph pieces and advances were not, so content within the decode limit could amplify into GiB strings/vectors, especially for `search`/`search_matches`. A per-page `TextBudget` (`src/content_budget.rs`) enforces documented **8 MiB** ceilings before reserves/pushes across text decode/pieces, CMap decode, `/ActualText` and advance accumulation; forms share the budget so repeated `/Do` cannot reset it, and violations return `Error::TooMany`. `tests/text_extraction_budget.rs` compresses a 9 MiB repeated `Tj` string under 64 KiB and asserts `extract_text`, `search` and `search_matches` refuse promptly with limit 8 MiB while normal `text.pdf` extraction is unchanged; `content_font.rs` keeps the borrowed-font fast path.
- **Bound flattened path points** (`#1656`): source paths were capped at 65,536 segments, but tiny positive flatness (`0.0001 i`) could expand each cubic into up to 256 points and millions of points/edge polygons before raster limits. `path_flat::MAX_FLAT_POINTS = 262_144` plus `Path::flatten_cap` checks the flattened-point budget before reserving/pushing and returns `Error::TooMany`; renderer fill and pending-clip paths propagate it while public `Path::flatten()`/`flatten_with()` stay unchanged. `crates/pdf2-render/tests/path_cap.rs` uses 1,024 cubics at `/FL 0.0001`; 57 focused path/clip/golden tests pass unchanged.
- **Bound `/DeviceN` colourant inventory** (`#1655`): `page_images` resolved and joined every `/DeviceN` colourant without a cap, while parser arrays allow up to 1,048,576 entries and repeated references to a 4096-byte name could clone into a multi-GiB label. `/DeviceN` colourant arrays are now capped at **32** (matching the renderer's `MAX_DEVICEN_COMPONENTS` and Table 133) before resolving entries, returning `Error::TooMany { what: "a /DeviceN colourant array", limit: 32 }`; aggregate bytes are bounded by 32 × the 4096-byte name cap. `tests/page_inventory.rs` keeps a valid `DeviceN(C0,C1)` summary exact and proves 33 repeated large-name references and cyclic references fail before resolution.

## [1.83.0] — 2026-12-27

This feature release adds editing and inspection capabilities across the library, CLI, renderer and wasm: attachment lifecycle edits, multi-range page labels, annotation flattening, page-content streams, annotation colour parity, Unicode text pages on opened documents, region rendering, structured page inventory, JSON form-data round trips, new-document annotation authoring, and wasm builder encryption and linearized saves.

### Added

- **CLI attachment lifecycle commands** (`#1636`): `update-attachment`, `remove-attachment` and `remove-page-attachment` replace or drop embedded-file attachments and page `/AF` associations through `MutableDocument`, with `--out`, `--password`, `--json` and atomic refusal before writing. Covered by `crates/pdf2-cli/tests/attach.rs` and the existing `wave20_features` suite.
- **Multi-range page labels from JSON** (`#1637`): `set-page-labels --ranges <file>` accepts a non-empty array of `{start, style?, prefix?, first?}` entries (zero-based `start`, matching `page-label-ranges --json`), applies them through `MutableDocument::set_page_labels`, refuses empty/duplicate/invalid entries and mixed range flags without writing `--out`, and keeps the single-range flags unchanged. Pinned by `crates/pdf2-cli/tests/set_page_labels.rs` and documented in `crates/pdf2-cli/README.md`.
- **Annotation flattening CLI** (`#1638`): `flatten-annotations` folds visible annotation appearances into page content for `--page <n>` or `--all` over `MutableDocument::flatten_page_annotations`/`flatten_all_annotations`, reports the flattened count in text and JSON, refuses missing/ambiguous selection and failed saves without creating `--out`, and preserves pixels on `tests/fixtures/colour-spaces.pdf` page 5. Pinned by `crates/pdf2-cli/tests/flatten_annotations.rs`.
- **Page-content editing CLI** (`#1639`): `replace-page-content`, `append-page-content`, `prepend-page-content` and `clear-page-content` edit one page's `/Contents` streams from raw `--content-file` bytes while preserving page boxes and resources; `crates/pdf2-cli/src/args_page_content.rs` and `crates/pdf2-cli/tests/page_content_edit.rs` cover round trips, rendering, JSON output and atomic refusals.
- **Annotation colour editing parity** (`#1640`): CLI `set-annotation-properties --spec` accepts `"color": [r,g,b]` for `/C` stroke colour and `"interiorColor": [r,g,b] | null` for `/IC`, and wasm `PdfDocument.setAnnotationColor(index, annotationIndex, color)` sets stroke colour alongside `setAnnotationInteriorColor`; components must be finite `0..=1`, refusals leave the document unchanged, and checks live in `crates/pdf2-cli/tests/wave16_features.rs` and `crates/pdf2-wasm/check-wave10.mjs`.
- **Unicode text pages on opened documents** (`#1642`): `MutableDocument::add_text_page` shares the validated builder text-page/Helvetica/Unifont path to append a page without changing existing pages or the catalog; CLI `add-text-page` accepts `--text` lines or a `--lines` JSON file with `--size`/`--width`/`--height`, and wasm `PdfDocument.addTextPage` returns incremental bytes. Covered by `tests/edit_text_page.rs`, `unicode_text`, `crates/pdf2-cli/tests/add_text_page.rs` and `crates/pdf2-wasm/check-unicode.mjs`.
- **Render a page region** (`#1641`): additive `RenderRegion`, `render_page_region` and `render_page_number_region` render a half-open device-pixel rectangle of the full-page raster by shifting the page transform and allocating only the cropped canvas; `pdf2 render --region x0,y0,x1,y1` exposes it with `--json`, refusing empty/out-of-bounds regions. Pixels equal the corresponding full-page crop across scale, background, rotation and crop box, pinned by `crates/pdf2-render/tests/region.rs` and `crates/pdf2-cli/tests/render_region.rs`.
- **Structured page inventory** (`#1643`): `Document::page_images`, `page_fonts` and `page_inventory` return bounded `PageInventory`/`PageImage`/`PageFont`/`FontDescendant` metadata for resource and inline images and fonts, with caps and malformed-resource refusals; CLI `images`/`fonts` share these readers and wasm exposes `pageImages(index)`, `pageFonts(index)` and `pageInventory(index)`. Pinned by `tests/page_inventory.rs`, CLI inspection suites and `crates/pdf2-wasm/check.mjs`.
- **Form-data export and import** (`#1645`): `Document::form_data` exports `FormData`/`FormDataField` (name, kind, primary value, all selected multi-choice values, default and `/Opt` choices; signature fields carry no value), and `MutableDocument::import_form_data`/`import_form_data_with_need_appearances` apply text, button and choice values by name in one atomic transaction, refusing unknown names, wrong kinds, changed read-only fields and value errors. CLI `export-form-data`/`import-form-data` and wasm `exportFormData`/`importFormData` expose the JSON shape, pinned by `tests/form_data.rs`, `crates/pdf2-cli/tests/form_data.rs` and `crates/pdf2-wasm/check-editing.mjs`.
- **New-document annotation authoring** (`#1646`): `DocumentBuilder` adds `add_uri_link_annotation`, `add_link_annotation`, `add_link_annotation_with_view` and `add_highlight_annotation`/`add_underline_annotation`/`add_strikeout_annotation`/`add_squiggly_annotation`/`add_square_annotation`/`add_circle_annotation`; the pure builders in `src/document_edit/annotation_build.rs` are shared with `MutableDocument`. Covered by `tests/builder_annotation_authoring.rs`, the renderer ink test and existing annotation authoring round trips.
- **wasm `PdfBuilder` encryption** (`#1644`): `PdfBuilder.encrypt(userPassword, ownerPassword, permissions)` wraps `DocumentBuilder::encrypt`, accepts string or `Uint8Array` passwords (with null/undefined for empty), validates finite signed 32-bit permissions before mutation, and keeps the builder reusable; checked in `crates/pdf2-wasm/check-builder-pdf2.mjs` for password open, wrong-password rejection, permissions `-276`, empty user password, byte-array passwords and invalid-argument atomicity.
- **wasm `PdfBuilder` linearized save** (`#1647`): `PdfBuilder.saveLinearized()` reuses `DocumentBuilder::save_linearized` and the builder metadata/Info overlay, returns linearized PDF bytes with a reusable builder, maps unsupported conditional-hint features to structured JS errors, and is covered by `crates/pdf2-wasm/check-builder-pdf2.mjs` and `check-builder.mjs`.

### Performance

- **Render a page region without the full-page canvas** (`#1641`): on a 4000×4000 device-pixel page (`tests/fixtures/colour-spaces.pdf` page 5 at `--scale 20`), rendering a 256×256 region allocates only the cropped canvas instead of the full page. Seven alternating warm runs of the release CLI on macOS 26.6.2 arm64 (Apple M3), comparing `target/release/pdf2 render tests/fixtures/colour-spaces.pdf --page 5 --scale 20 --out /tmp/full.png` with the same command plus `--region 1000,1000,1256,1256`, measure median **117.137 ms → 3.057 ms** (−97.4%, 38.3× faster) and a **114 048 → 1 194 B** PNG; the region pixels equal the full-page crop as pinned by `crates/pdf2-render/tests/region.rs` and `crates/pdf2-cli/tests/render_region.rs`.

## [1.82.1] — 2026-12-27

This maintenance patch fixes outline and annotation geometry edge cases, bounds three untrusted-input paths, and reduces text extraction and group-rendering allocations without adding features or changing the public API.

### Fixed

- **Vertical traced glyphs report their column advance** (`#1623`): `GlyphBox.advance` for `/WMode 1` fonts now follows the text matrix's vertical axis instead of always applying the advance horizontally. Under an anisotropic `Tm 4 0 0 1` text matrix a 100-unit vertical advance previously reported 400 and now reports 100, matching the pen movement; covered by `vertical_writing.rs` (5 tests) and `glyph_boxes.rs` (13 tests).
- **Indirect rectangle and BBox entries resolve** (`#1624`): Form `/BBox`, transparent-group `/BBox` and annotation `/Rect` now resolve both the array and each numeric entry, as required by ISO 32000-2 §7.3.10. A Form XObject with `/BBox [0 0 100 6 0 R]` previously reported `Do` and painted nothing; the new regression asserts the resolved clip and pixels, alongside indirect XObject/annotation/group tests (17 focused tests).
- **Tr modes 5 and 6 paint before adding the glyph clip** (`#1625`): outline text now paints its fill/stroke under the prior clip and only then intersects its outline into the clip, so the centred mode 5/6 stroke keeps its outer half; mode 7 still paints nothing and clips. The pre-fix mode 5/6 pixel assertion failed at the outer stroke point and now passes with the clipping follow-up verified (7 focused tests), without changing outline or Type 3 mode behavior.

### Performance

- **Composite only dirty offscreen-group rows** (`#1629`): `Canvas` exposes its dirty row range and isolated transparency groups, soft-mask groups and annotation appearance buffers scan and touch only that range instead of the whole page. Reproducible macOS arm64 release probe (3000×3000 page, small 100×100 `/CA 0.5` annotation, 7 repetitions × 2 renders): median **6.295708 → 1.559730 ms/render (−75.2%)**; allocations and bytes unchanged; output hash `1261b4e9f3128645` identical. Focused transparency, blend, soft-mask, annotation, pattern and golden suites pass (53 tests).
- **Keep short text-extraction content operands inline** (`#1630`): the interpreter keeps up to eight operands inline and spills to a heap vector only past eight, preserving the 4096-operand limit and parser behavior. Reproducible `cargo run --release -p pdf2-bench -- --runs 1 --json` on macOS arm64: `pages-1000` allocations **29,976 → 28,976 (−1,000)** and alloc bytes **4,900,959 → 4,516,959 (−384,000)**; `fixtures` allocations **28,604 → 28,169 (−435)** and bytes **3,975,343 → 3,808,303 (−167,040)**; `corpus` allocations **5,736 → 5,709** and bytes **3,346,919 → 3,336,551**. Text timing stayed flat within noise (**555,942 → 556,286 pages/s**); all content/text-focused suites passed (64 tests).
- **Remove per-operator colour allocations** (`#1631`): `sc`/`SC`/`scn`/`SCN` use a 16-value stack buffer with heap spill only for longer component lists, and `Do`/`cs`/`sh`/pattern operands borrow names instead of cloning. Reproducible macOS arm64 release probe (50,000 DeviceRGB `scn` operators per page, 7 repetitions × 5 renders): median **6.489308 → 5.458883 ms/render (−15.9%)**, allocations **100,068 → 50,067 (−50,001)**, alloc bytes **3,556,762 → 1,956,753 (−1,600,009)**, output hash `569b9a4744e33025` identical. Shading, pattern, pattern-text, rendering-completeness, colour-space and rendering-gap suites passed (36 tests).

### Security

- **Cap aggregate article-thread beads** (`#1626`): thread and per-thread bead caps were independent, so repeating one 4095-bead ring across the allowed 4096 `/Threads` entries could retain ~16.7 million beads from a small file. A shared aggregate bead budget now refuses the second copy at the cap; a crafted two-thread PDF with a 4095-bead ring returns `Error::TooMany` instead of succeeding (63 lines of regression test plus existing authoring round trips).
- **Clamp squiggly annotation segment counts** (`#1627`): a finite but huge `/QuadPoints` separation cast to `usize` saturated to `usize::MAX` and the `+ 1` panicked in debug builds (and wrapped to two segments in release). Segment counts are now clamped to 2–512 before allocation in both synthesized and authored annotation appearances; a 1e20-coordinate Squiggly regression panicked with `attempt to add with overflow` before the fix and renders cleanly after it.
- **Bound mesh `/BitsPerFlag`** (`#1628`): mesh flag bits accepted any positive integer; `4294967295` overflowed the patch-bit sum in debug builds, while values above 32 made the reader silently return an empty mesh. `/BitsPerFlag` is now validated to `1..=32` like the coordinate/component widths; regressions assert both `4294967295` and `33` report `sh` and paint nothing (10 mesh tests pass).

## [1.82.0] — 2026-12-25

### Added

- **Paint outline text with shading and tiling patterns**: pattern fill, stroke and fill+stroke now use anti-aliased glyph coverage with pattern transforms anchored to the content CTM. Empty `/Pattern` spaces no longer fall back to stale black; unrestricted constant patterns retain the solid edge-cache path, single-paint runs share tiling work, and Type 3 inherited-pattern behavior remains explicit. Added `make_pattern_text.py` and its embedded-font `pattern-text.pdf` generator entry, arithmetic renderer tests, and gradient-hue assertions for `ShowText-ShadingPattern.pdf`.

- **Opt-in last-resort CMYK colour management** (`pdf2-render/icc-default-cmyk`): the CC0 `CGATS001Compat-v2-micro.icc` profile (8 464 bytes, SHA-256 `73e1ba37d2bad5bab2a964f40a9eed96209666efc067c3322626214bbef234a0`) is parsed once per thread without a document object number and applied only after explicit `/ICCBased`, `/DefaultCMYK` and catalog CMYK `/OutputIntents`. Content, images, shadings, plain DCT CMYK, YCCK and direct CMYK JPX samples use the selected profile without synthetic PDF objects; default and existing `icc` renders are unchanged, and wasm does not forward the feature. This is a perceptual display fallback, not a universal SWOP replacement or a claim of universal CMYK fidelity.
- **Opt-in Catmull-Rom image magnification**: `ImageInterpolation::{Bilinear, Bicubic}` and four additive `*_with_interpolation` render entry points leave `RenderOptions` unchanged, while wasm gains `renderPageBicubic` without changing `renderPage`. Native image dimensions determine magnification, so cache history cannot select a different filter; default output keeps the existing nearest/bilinear behavior. Bicubic is limited to opaque, unmasked `/Interpolate true` images magnified on both axes. The raw 40-position step extrema **−18.8540625 / 273.8540625** are bounded to **[−8, 263]** before byte conversion, meeting the 8-level ringing bound.
- **Common EUC predefined CMap rendering**: `EUC-H`, `GB-EUC-H` (`gbk`), `CNS-EUC-H/V` (`cns`) and `KSC-EUC-H` (`korean`) now resolve direct and `usecmap`-inherited encodings through CIDs with `/W`, `/DW`, `/W2`, `/DW2`, `/CIDToGIDMap` and `/WMode`. Five generated tables gain 8 230 raw appendix bytes; default and all-feature Identity-H/V oracle suites pass. `cargo run -q -p xtask -- wasm-package` measures npm gzip **3 403 829 → 3 406 252 B (+2 423)** and demo gzip **3 545 512 → 3 546 050 B (+538)**, within the budgets then in force.
- **Complete all 47 predefined CMap rendering mappings**: the remaining 37 Adobe Japan1/GB1/CNS1/Korea1 tables now carry generated code-space and code → CID appendices, so every vendored predefined name renders when its existing family feature is enabled. `crates/pdf2-render/tests/cid_cmap_family.rs` checks two literal Adobe-source code/CID pairs per new table and proves Identity-H pixels and glyph geometry; all appendices total 461 460 raw bytes. Local gzip rises **3 406 252 → 3 475 899 B npm (+69 647)**, **3 546 050 → 3 616 811 B demo (+70 761)**, **456 568 → 526 581 B browser smoke (+70 013)** and **468 074 → 537 118 B WASI smoke (+69 044)**; package budgets step to **3430/3580 KiB** and smoke budgets to **525/535 KiB** with runner-aware headroom.
- **XMP well-formedness and PDF/A extension schemas**: the bounded `pdf2::xmp_xml` read model provides strict validation and a separately lenient legacy preservation mode. `pdfa-xmp-syntax` checks XML and the implemented XMP/RDF package shape, while `pdfa-xmp-extension` validates discovered PDF/A-1/2/3 extension containers, schemas, properties, types and fields; PDF/A-4 applies syntax checks only. Metadata walks report object/stream exhaustion instead of silently omitting packets, and PDF/A-1 metadata `/Filter` rejection covers non-catalog streams. Wave-16 and audit fixtures regenerate through `cargo fixtures`; extension-property membership and property-value correctness remain outside the implemented scope.
- **Bounded linearised `DocumentBuilder` output**: `DocumentBuilder::save_linearized` writes classic-xref files with reference renumbering, OpenAction first-page selection, exact linearization geometry, two linked xref sections, and page-offset and shared-object hint tables for single-page and fully page-private multi-page builders. Every object shared by multiple page-owned graphs is refused with `Error::Unsupported` because fractional shared numerators are not implemented; documents requiring other unimplemented conditional hint tables are also refused rather than emitted incomplete. This is deliberately not a general Annex F writer, and arbitrary opened-document rewriting remains outside its scope.
- **Borrowed page-slice iteration**: `Document::with_pages` runs a closure over the cached page slice without cloning every page's resolved resources and content IDs. The existing `Document::pages` accessor is unchanged, and `borrowed_pages_match_the_cloning_accessor` proves both forms return equal complete `Page` values.

### Fixed

- **Render Windows symbolic simple TrueType cmaps**: `(3,0)` subtables now try `0xF000 | code` before the bare code. Descriptor `/Flags 4` gives symbolic fonts symbol-map precedence; non-symbolic fonts keep encoding/Unicode authority with Mac Roman and symbol fallbacks. Embedded-font cache keys include the symbolic flag so identical program bytes cannot alias across precedence modes. Missing and unconsultable `(3,2)` cmaps remain reported as `font:TrueType-without-cmap`; CID/CFF dispatch is unchanged. Unit and generated-page coverage lives in `crates/pdf2-render/src/font/symbolic_tests.rs`, `crates/pdf2-render/tests/symbolic_truetype.rs` and `tests/fixtures/make_symbolic_truetype.py`.
- **Compose predefined vertical CMaps with their Adobe V overrides**: 43 Japan1/GB1/CNS1/Korea1 `-V` aliases no longer reuse only the horizontal CID ranges. Compact override tails add **5 953 raw bytes** across all generated tables (**3 945 B** in the default-feature Japan1 + GB1-core data); vertical lookups check V first and then fall back to H, while horizontal mappings, code spaces and text tables stay unchanged. `CNS2-H` data remains byte-identical, `CNS2-V` maps identically to it, and standalone `CNS-EUC-V` is preserved. Literal direct tests cover every affected alias, and renderer oracles pin V CIDs with `/W2`, `/DW2` and CID-to-GID metrics. Clean HEAD → fixed `cargo run -q -p xtask -- wasm-package` measurements are npm raw wasm **9 292 958 → 9 268 659 B (−24 299)** and gzip total **3 475 703 → 3 470 528 B (−5 175)**; demo raw wasm **9 818 517 → 9 792 591 B (−25 926)** and gzip total **3 614 427 → 3 605 177 B (−9 250)**. The **3430/3580 KiB** budgets are unchanged.
- **Harden XMP parsing and PDF/A metadata validation**: strict XML now enforces attribute separation, namespace QNames, XML 1.0 characters and Name productions, XML-only whitespace and declaration grammar, with decoded entities and XML line-end/attribute normalization. Namespace-aware `properties`, `property_values`, `has_property` and `Element::simple_text` replace spoofable raw identification scans and preserve untrimmed simple values for Info/XMP comparisons. Reads are restricted to direct properties of top-level `rdf:Description` elements, and identification prefix/namespace checks use actual properties rather than unused declarations or nested struct fields. XMP syntax requires the implemented `x:xmpmeta`/`rdf:RDF` package shape; arbitrary XML roots no longer pass. Extension validation excludes namespace declarations, matches namespace URIs exactly, retains damaged containers in extension context, applies profile-correct standardized types, collects custom types only from valid value-type sequences, rejects damaged RDF shorthand/reserved attributes, and validates URI characters, percent escapes and IP-literal brackets without claiming scheme-specific semantics. These are named implemented checks, not full PDF/A conformance or deferred property membership/value correctness.

### Security

- **Bound XMP work before allocation and across validator walks**: every secondary metadata stream uses the 1 MiB XMP ceiling during decompression, with an explicit syntax finding on exhaustion; a compressed 8 MiB regression with a truncated zlib trailer proves the bounded read stops before full decode. Metadata object/stream limits emit findings in syntax, extension, encoding and PDF/A-1 filter rules, and the catalog packet slot is reserved. The public XML parser additionally caps total nodes (including comments, CDATA and PIs), total attributes and decoded-tree bytes at 32,768 nodes, 65,536 attributes and 4 MiB, with ordered-set duplicate checks; legacy preservation retains its lexical/namespace leniency under the same resource caps.

### Performance

- **Measure the CMYK fallback rather than assuming fidelity or speed**: `corpus/tier-a/cmykjpeg.pdf` at 4×4 blocks moves from mean **8.457811 to 8.263982** (over **0.060111 → 0.059748**) with unchanged Poppler–MuPDF spread **0.358201 mean / 0.000248 over**; it remains **OVER** and is not added to the oracle cases. A single render measured **122.8 → 223.6 ms**, so no speedup is claimed. The profile is **7 920 bytes gzip -9**. Default raw wasm measures **11 383 692 → 11 385 345 B (+1 653)**; packaged npm wasm measures **9 290 998 → 9 289 892 B (−1 106)** and **3 441 735 → 3 441 523 B gzip -9 (−212)**, with no feature forwarding.
- **Deterministic header-only CMYK JPX verification**: the mandated fixture dispatch generated the 234-byte enumerated-CMYK `cmyk-header.jp2` twice with identical SHA-256 `1113de9d36cb59fc7b24380a9e2c46c9e4ac1a5bbfbe890e977220a312ecaad7`. Three new cache/JPX/initial-ink regressions, 40 directly affected existing image/cache tests and 38 colour/ICC tests pass, with focused rustfmt and default/`icc`/new-feature Clippy clean. Focused default and `icc jpx` compatibility runs also pass **58** and **67 tests**. This was focused correctness verification, not a new oracle, speed or fidelity measurement.
- **Measured bicubic quality and cost** (macOS arm64, release, seven alternating AB/BA pairs): smooth-signal RMSE/PSNR moves **2.762103 / 39.306007 dB → 2.558172 / 39.972209 dB**, and step RMSE/PSNR **36.643553 / 16.850852 dB → 33.605803 / 17.602518 dB**. This is not a speed win: axis-aligned magnification measures **1.045125 → 2.635750 ms**, rotated **3.080291 → 7.165458 ms**, `images.pdf` scale 1 **0.049250 → 0.064750 ms**, and scale 2 **0.112209 → 0.156666 ms**; the minification control is slower at **0.110417 → 0.114166 ms**. Allocation counts/bytes and every timing are recorded in `docs/PERFORMANCE.md`. Fresh `wasm-opt -O` artifacts grow **3 491 518 → 3 497 572 gzip B (+6 054)** npm total and **3 634 655 → 3 639 612 gzip B (+4 957)** demo total, both inside their current budgets.
- **Avoid deep page-vector clones in corpus measurement**: the benchmark's read, walk, extraction, render and allocation passes now iterate through `Document::with_pages`. On macOS arm64 (Apple M3), seven interleaved base/candidate process pairs with three timed repetitions each (`cargo +stable run --release -q -p pdf2-bench -- --runs 3 --json`, medians) move `pages-1000` render wall time **14.339958 → 14.268104 ms (−0.50%)**, page walking **583 977 → 612 166 pages/s (+4.83%)**, text extraction **500 642 → 518 139 pages/s (+3.49%)**, allocations **34 977 → 29 976 (−14.30%)** and allocation bytes **5 210 959 → 4 900 959 (−5.95%)**. The baseline was re-recorded because every group avoids one deep page-vector clone per open, not to suppress host noise.

### Fixed

- **Render Type 3 text according to ISO 32000-2 §9.3.6**: modes 3 and 7 run no charproc, modes 4–6 run the glyph description as authored, and modes 4–7 add nothing to the clipping path; modes 0–2 and outline Type 1/TrueType clipping are unchanged. The five-page `tr-clip-type3.pdf` generator and `tr_clip_type3.rs` use visible charproc ink plus a partial subsequent rectangle to distinguish paint from no-paint and clip from no-clip, and the false Type 3 `text-clip` report is removed.
- **Initialize managed DeviceCMYK from the specified initial ink**: under `icc-default-cmyk`, direct and resource-aliased `/DeviceCMYK cs`/`CS` preserve the originating device kind and transform Table 74's `[0 0 0 1]` for both fill and stroke instead of using generic ICC zero components. Feature-dependent expectations and a separate reviewed calibration golden record the exact managed pixels; the default golden and existing `icc` expectations remain byte-identical. Soft-mask four-component `/BC`, non-CMYK DCT/JPX conversion, YCCK+`/Matte` and codestream-carried JPX ICC remain explicit boundaries in `docs/RENDERING.md`.
- **Preserve profile identity in image caches and header-only JPX**: decoded-image caches bypass explicit ICC spaces and default/output-profile contexts whose identity is absent from their keys, while stable naive images retain caching and optional-content checks. Header-only enumerated-CMYK JPX resolves the selected default/catalog/bundled space after reading its component count, with dictionary `/ColorSpace` retaining priority. Bidirectional Form cache tests, default/catalog/precedence/fallback JPX tests and alias/direct initial-ink tests pass.
- **Guard and stabilize opt-in bicubic painting**: empty axis ranges return before row slicing, with a 40×40 page/image-at-x=50 regression; native dimensions travel through streaming, small-image and large-cache paint paths so native-minified scale 2 selects the same fallback after scale 1 as with a fresh cache. The axis-aligned fast path caches horizontally interpolated source rows, and both paint paths bound the reconstructed sample to [−8, 263] before byte conversion. Cached grids can still produce different resampled pixels by history, and a mismatched cached grid may blend even when `/Interpolate` is false; the documentation and tests state that existing behavior explicitly. The public `RenderOptions` struct remains unchanged, avoiding an exhaustive-literal semver break.

## [1.81.0] — 2026-12-25

### Added

- **Unicode text authoring with bundled Unifont Type 3 fonts** (#1561, #1562, #1563, #1569): `DocumentBuilder::add_text_page` / `TextLine` and wasm `PdfBuilder.addTextPage`, plus `unicode_text_width` / `unicodeTextWidth`, author BMP and supplementary-plane text with GNU Unifont 16.0.04 glyphs, Type 3 `/ToUnicode` and `/ActualText`, zero-width combining marks, basic Arabic joining and Hebrew visual reordering; WinAnsi-only lines keep Helvetica, and `no_std` authoring returns `Error::Unsupported` before mutation. Emoji skin-tone modifier sequences are refused with `Error::Unsupported` rather than dropping modifier ink (#1569); supplementary variation selectors remain ignorable.
- **Predefined CJK CMap CID mappings for rendering** (#1566): `90ms-RKSJ-H`, `UniJIS-UCS2-H`, `GBK-EUC-H` (`gbk-core`), `B5pc-H` (`cns`) and `KSCms-UHC-H` (`korean`), including their `-V` aliases, resolve direct and `usecmap`-inherited predefined encodings through CIDs while honouring `/W`, `/DW`, `/W2`, `/DW2`, `/CIDToGIDMap` and `/WMode`; the remaining 42 vendored tables stay extraction-only and report `font:Type0-cmap`. Generated horizontal/vertical fixtures match Identity-H/V; an independent Poppler comparison on a generated `90ms-RKSJ-H` page found 0 differing pixels (the corpus sample has no embeddable font program, so no corpus pixel claim is made).
- **Core GBK extraction and rendering by default** (#1593): the new default `gbk-core` feature carries `GBK-EUC-H`, `UniGB-UCS2` and the generated GB1 inverse Unicode map for Type0 recovery; existing `gbk` users keep the full extended family through `gbk = ["gbk-core"]`, and `pdf2-render`/`pdf2-cli` forward `gbk-core`. Tier A `issue2128r.pdf` extracts without caller features; measured local gzip cost was 66 063 browser, 66 622 WASI, 70 446 npm and 65 224 demo bytes.
- **Recover Type0 text without `/ToUnicode`** (#1589): Identity-H/V and embedded-CMap Type0 text now use Adobe ordering inverse Unicode CMaps plus embedded sfnt Unicode cmaps/glyph names through `/CIDToGIDMap`; Tier A corpus completeness rises to 25/26 fully readable and 26 rendered, with `arial_unicode_en_cidfont.pdf` extracting `This is an Arial Unicode PDF \nfrom OpenOffice.` Ambiguous or absent evidence stays a named `Unsupported` error; bare CFF and CID-keyed CFF charset inversion remain explicit boundaries.
- **Structured wasm errors and object text geometry** (#1565): every core error keeps its human-readable `message` and adds stable `code` plus applicable `what`/`offset`/`limit` fields, including render and contextual date paths; new `spanDetails`, `glyphDetails` and `searchMatchDetails` expose existing core/renderer geometry. Existing flat-array accessors and core text APIs are unchanged.
- **Standalone `pdf2` validation profile and repeated `--profile`** (#1564): `--profile pdf2` composes the ISO 32000-2 wave 21/22/24/25 validators without PDF/A-only signature/appearance rules; repeatable `--profile` options are applied in command-line order, multi-profile text/JSON findings carry the profile name, aggregate exit status fails on any findings, existing single-profile and no-profile output shapes stay intact, and unknown names are refused with the supported-profile list.
- **Apply catalog `/OutputIntents` to device colour** (#1583, proof #1586): with the renderer `icc` feature enabled, resolve and cache `/DestOutputProfile` streams (preferring `GTS_PDFA1`) and apply the matching profile to DeviceRGB/DeviceGray/DeviceCMYK content, images and shadings while preserving explicit `/ICCBased` and `/Default*` priority; unmanaged output remains when `icc` is off or the profile is missing/unusable, and no default CMYK profile is invented. Follow-up proof outside the benchmark corpus confirms managed DeviceCMYK equals explicit `/ICCBased` and that PDF/A-first selection differs from a listed Display P3 intent.
- **Honour independent crypt filter classes** (#1581): `/StrF`, `/StmF` and `/EFF` now use independent `Kind` handlers instead of refusing mixed classes; `/EFF` defaults to `/StmF`, explicit `/Crypt`, metadata, XRef and the existing all-Identity string/stream shortcut are preserved, and incremental saves re-encrypt appended objects with their own class. Generated R4/R6 fixtures and an incremental save round-trip cover plaintext strings, encrypted streams and independently handled embedded files.
- **Preserve unmodelled XMP properties on metadata edits** (#1582): structured edits replace modeled values through a bounded XML source splice while retaining existing XMP namespaces, attributes, elements, custom extension properties and sibling content byte-for-byte; malformed, unsupported or oversized packets are refused before changing the overlay, and raw `set_metadata` replacement behavior is unchanged. Documented limits are valid UTF-8 XML, no DTD, 1 MiB packet, 128 depth, 16 384 elements and 256 attributes/element; this is property preservation, not schema/PDF/A validation.
- **Browser form editing and PDF creation in the demo** (#1559, #1560, #1561, #1562): the demo editor edits text, multiline, comb, checkbox and single/multi-select choice fields with appearance rebuild and edited-byte download, and the New PDF dialog uses `PdfBuilder` with Unicode text pages, metadata, page size and optional fields. `formFields()[].values` exposes every selected choice value, and `formFields()[].states` / `Field::button_states` expose button states; unsupported, radio and push-button fields stay read-only instead of guessing `On`.

### Performance

- **Borrow image streams before cache lookup** (#1568): image cache hits and direct misses are consulted through `Document::with_object` before cloning the XObject or compressed payload. On macOS arm64 release probes with the repository counting allocator (7 interleaved pairs, medians), the generated `big-image.pdf` fixture warm cache path drops **104 239 → 61 863 B/render (−40.65%)** and **42 376 B / 15 allocations per render**; the cold first cached render drops **4 068 721 → 4 026 345 B (−1.04%)** and scale 1 → 0.5 drops **1 505 643 → 1 463 267 B (−2.81%)**. CPU/wall movement is within 0.35% (neutral); rendered hashes are unchanged, including `book.pdf`, `images.pdf` and Tier A corpus.
- **Index interpolation rows without minify tables** (#1573): vertical magnification alone now allocates the dense horizontal table, minified paints keep per-pixel arithmetic with neither row map nor table, and a bidirectional run cursor replaces linear source-row lookups. On macOS arm64 release probes (7 interleaved pairs, medians), the generated `big-image.pdf` fixture at warm scale 1 → 0.5 measures **0.45357 → 0.38482 ms/render CPU (−15.16%)**, **0.46325 → 0.39345 ms wall (−15.07%)** and **1 505 643 → 57 963 B/render allocations (−96.15%)**; warm scale 2 is **−2.57% CPU** with allocations **104 239 → 81 663 B (−21.66%)**, and the true magnified-table path is **−1.18% CPU** with unchanged allocations. `corpus/tier-a` cached scale 1 is neutral (**4.11416 → 4.10186 ms, −0.30%**); output hashes are unchanged and the fast painter matches the generic sampler byte-for-byte across eight transforms.
- **Binary-search CID metrics and CFF maps** (#1574): sort `/W` runs and resolve both `/W` and `/W2` with the same `partition_point` range check used by `content_cid.rs`; CFF CID/GID pairs are sorted by CID then GID and resolved with `partition_point`, preserving the first mapping for duplicate CIDs. On synthetic **1024-reverse-order-run / 20 000-glyph** CID pages (macOS 26.6.2 arm64, release, counting allocator, fresh rebased seven-pair AB/BA probe: base `598e16c8` → candidate `06449f7b`, medians), horizontal `/W` measures **4.72830 → 1.66595 ms/render CPU (−64.77%)**, **4.78466 → 1.72265 ms wall (−64.00%)**; vertical `/W2` measures **6.49690 → 2.11215 ms/render CPU (−67.49%)**, **6.56012 → 2.17056 ms wall (−66.91%)**. Allocation bytes and counts are unchanged (607 536 B / 24 040 per process horizontal; 1 205 498 B / 44 780 per process vertical), every sample matched the original RGBA hashes (`d3a1a785…5984`, `c5d5a393…37`), and reverse-order `/W` and `/W2` advance tests were added. The original PR's `corpus/tier-a/cid_cff.pdf` workload is neutral (**+0.02%**) with unchanged allocations; **no CFF speedup is claimed**, and the measured wins are synthetic `/W` and `/W2` workloads, not corpus-wide claims.
- **Share embedded fonts across renders** (#1579): a thread-local cache bounded to **16 entries / 8 MiB key bytes** reuses parsed `Rc<Font>` instances keyed by reader kind, full decoded program bytes and encoding. On macOS arm64 release probes (7 interleaved pairs, medians), `book.pdf` measures **3.92945 → 3.73780 ms/render CPU (−4.88%)**, allocations **1 688 433 → 1 165 393 B (−30.98%)** and allocation count **94 100 → 48 900**; `corpus/tier-a/ArabicCIDTrueType.pdf` measures **−1.11% CPU** and **−35.77% allocations**, and `cid_cff.pdf` **−0.61% CPU** and **−76.63% allocations**. Synthetic horizontal and vertical 20 000-glyph CID pages are CPU-neutral with small allocation reductions; all output hashes, including Tier A, `big-image.pdf` and `images.pdf`, are unchanged.

### Fixed

- **Resolve indirect font dispatch entries** (#1575): renderer and extraction dispatch now resolve indirect font `/Subtype`, Type 3 `/FontMatrix` arrays and numeric entries, and CID descendant `/Subtype` and `/WMode` through bounded document lookups. Fixes Type 3 parsing at 25 pt instead of 50 pt with a missing scaled glyph, wrong indirect `/WMode` glyph placement, `font:CIDFontType0-unknown` dispatch, indirect Type 0 subtypes reporting `drew-nothing`, and empty extraction that now returns `A`.
- **Resolve indirect tiling pattern entries** (#1580): indirect `/PatternType`, cell `/BBox` (including numeric array entries), `/XStep`, `/YStep`, `/PaintType` and `/TilingType` are resolved through the bounded document lookup; a generated page that previously reported `pattern×1` now paints the expected red stencil coverage on the exact 2.5-device-pixel `/TilingType 2` lattice and reports cleanly.
- **Resolve indirect shading and function entries** (#1592): indirect `/ColorSpace`, `/ShadingType` and shading/function entries are resolved through shared bounded entry helpers, preserving output-intent profile remapping; new regressions cover the previously unsupported indirect shading paths, and the shading/mesh/shading-pattern suites remain green.
- **Generate default appearances for appearance-less Square and Line annotations** (#1595): annotations without `/AP` now derive narrow default appearances from `/C` and `/BS /W` or `/Border`; the explicit `/AP` path is unchanged. Pixel tests cover Square border/interior/outside, `/BS` width precedence over `/Border` for `/Line`, and an explicit blue appearance remaining blue.
- **Synthesize default appearances for graphic annotations**: Circle, Square with `/IC` interior fill, Polygon, PolyLine/Polyline, Ink, Highlight, Underline, StrikeOut, Squiggly, Text, FileAttachment and Caret annotations without usable `/N` now use deterministic renderer-local Form XObjects derived from their standard geometry, colour and border entries. Square/Circle honor solid, dashed, beveled and inset borders; markup follows `/QuadPoints`. Explicit `/AP /N` streams and non-empty state dictionaries, hidden/NoView handling and existing Square/Line geometry retain their behavior (an `/AS` miss still draws nothing; an empty state dictionary falls back), while Link, Popup, Widget, FreeText, Stamp and Redact remain unpainted without an appearance. `tests/fixtures/make_annotation_defaults.py` defines a five-page fixture and `crates/pdf2-render/tests/annotation_defaults.rs` defines focused pixel/geometry coverage.

### Security

- **Cap parser array entries** (#1567): direct parsing and Flate-compressed `/ObjStm` lookups now enforce `DEFAULT_OBJECT_LIMIT` as the generic outer array ceiling before the array is built, while preserving lower domain-specific errors such as `/Kids` entries reporting `Error::TooMany { what: "/Kids entries", limit: DEFAULT_PAGE_LIMIT }`; exact-limit arrays remain accepted.
- **Cap content path construction** (#1570): a `ContentPath` wrapper enforces O(1) **65 536-subpath and 65 536-segment** budgets with named `Error::TooMany` failures; `re` inserts four segments atomically and implicit subpaths after `h` are budgeted. Exact-limit paths stay valid, the existing dash-segment cap is preserved, and the public geometry `Path` API is unchanged.
- **Cap aggregate xref entries** (#1571): `/Prev` and hybrid `/XRefStm` chains now count previously unseen object numbers before merging and refuse more than `DEFAULT_OBJECT_LIMIT` aggregate entries with `Error::TooMany { what: "cross-reference entries", limit }`; duplicate object numbers retain newest-wins behavior.
- **Replace unmaintained `ttf-parser` and gate the full workspace** (#1587, net of #1577 → revert #1584): `pdf2-render` and the root extraction crate now use `skrifa 0.50` / `read-fonts 0.47` with `libm` for `no_std`; `ttf-parser 0.25.1` is absent from the workspace graph, addressing **RUSTSEC-2026-0192**. CI deny now runs `--all-features --workspace`, covers the internal oracle licence, documents the `Unicode-3.0` allowance and the unavoidable `syn` duplicate, and adds no advisory ignore. `#1577` recorded 14/14 saved base PNG comparisons byte-identical (book, text, paths, OpenType, vertical writing, PDF/A TrueType, CFF, embedded/TrueType-without-cmap, Arabic CID); `#1587` reran `cargo gate --full` and workspace deny cleanly.

Individual PRs and final integrated runner run 51824736834 are green; the combined release gate and corpus/wasm render histories run at the 1.81.0 cut.

## [1.80.1] — 2026-12-24

### Performance

- **Fill opaque full-coverage raster runs in one pass** (#1553): fixtures render **10.327 → 10.141 ms (−1.80%)**, `fixtures.render_pages_s` **30 987 → 31 556 (+1.84%)**, and `book.pdf` 500-render user CPU **1.080 → 1.000 s (−7.4%)** on macOS arm64; output hashes unchanged and allocations unchanged.
- **Cache decoded page content across repeated reads** (#1554): bounded 64 KiB-entry / 4 MiB FIFO on `Document`, shared by extraction, spans and search and cleared by `set_decoded_limit`; `corpus.read_mb_s` **1 150.2 → 1 165.1 (+1.3%)** raw median (**+29.5 MB/s, +2.6%** median paired delta), repeated `book.pdf` render **1.076 → 0.903 s (−16.1%)**, hashes unchanged.
- **Test short glyph edges against the odd-eighth grid directly** (#1555): one exact predicate replaces the four-offset row loop for edges at most 1/4 high; `book.pdf` 500-render user CPU median **1.064 → 0.951 s (−10.6%)** over four pairs, hashes unchanged.

### Fixed

- **Keep zero-length dash entries in the pattern** (#1545): zero slots now retain their alternation place instead of being filtered, so `[0 10] 0 d` paints nothing and `[5 0 5 10] 0 d` keeps its phase; covered by `tests/dash_zero.rs`, `dash_segments_cap` and golden tests.
- **Subtract Tc/Tw from vertical glyph advances** (#1546): vertical writing now subtracts character and single-byte word spacing from the downward advance per §9.3.2/9.3.3, matching extraction; pinned by `vertical_writing`.
- **Clip effective CropBox to MediaBox** (#1547): both page-tree paths intersect the crop box with the media box, so a crop box extending past the media box no longer renders outside it; pinned by `crop_box_clip` and the adjusted `cropbox.pdf` fixture.

### Security

- **Cap classic xref subsection entries before reserving** (#1542): a subsection past the object limit is refused with `TooMany` before allocating the entry table; adversarial test builds a 1 MiB xref with `0 1048577`.
- **Cap aggregate form widgets** (#1543): `/AcroForm /Fields` and widget `/Kids` share one 65 536 widget bound so repeated subtrees cannot multiply clones.
- **Bound dash segments per stroke** (#1544): dash rendering refuses more than 65 536 emitted segments across a stroked fill with `TooMany`.

Individual PRs are green; combined release gate and corpus/wasm render histories run at the 1.80.1 cut.

## [1.80.0] — 2026-12-24

### Added

- **Wave-25 PDF 2.0 presentation validation** (#1541): five bounded clauses applied through the PDF/A-1b/2b/3b/4 profiles — `pdf2-annotation-border` (annotation `/Border` styles and values; §12.5.4), `pdf2-annotation-colour` (`/C`/`/IC` colour arrays; §12.5.3), `pdf2-page-tabs` (page `/Tabs` tab-order names; §7.7.3.3), `pdf2-catalog-display` (catalog `/PageMode`/`/PageLayout`; §7.7.2) and `pdf2-viewer-preferences` (`/ViewerPreferences` flags and name modes; §12.2). Ten generated clean/damaged fixtures via `make_pdfa_validation15.py`, CLI text/JSON tests, and `docs/plans/validation.md` progress.
- **Wave-25 document assembly and page import** (#1548): five capabilities — `MutableDocument::import_page_at`/`import_pages`/`merge_document` with inherited geometry/resources, annotation/object-graph remapping and atomic limits; `DocumentBuilder::import_page`/`import_pages`/`merge_documents`; `DocumentBuilder::extract_pages`; CLI `import-page --at`/`import-pages`/`import-document`/`merge`/`extract-pages`; and wasm `PdfDocument::importPageAt`/`importPages`/`mergeDocument`/`extractPages` plus `PdfBuilder` import methods, with `check-wave25.mjs` and measured npm/demo budgets.

### Performance

- **Borrow form XObject dictionaries and streams during text extraction** (#1550): `src/content_form.rs` reads the cached form dictionary and stream via `with_object`/`stream_data` instead of cloning every form stream payload. On macOS arm64 with `PDF2_CORPUS=corpus/tier-a pdf2-bench --runs 7` (4 interleaved pairs, medians): corpus text **37 229.5 → 38 705.3 pages/s (+3.96%)**, fixtures text **261 360.2 → 266 525.5 pages/s (+1.98%)**, corpus allocations **6 721 → 5 638 (−16.1%)** and allocation bytes **3 005 952 → 2 270 757 (−24.5%)**, with identical text (`13bba1c9…a09c`) and 338-page render (`36272e1e…6870`) hashes.

Individual PRs are green; combined release gate and corpus/wasm render histories run at the 1.80.0 cut.

## [1.79.1] — 2026-12-24

### Performance

- **Faster bilinear and calculator shading paint** (#1533): component-major transposed bilinear rows and fixed-size calculator outputs; corpus render pass **14.296 → 13.770 ms (−3.7%)**, `function_based_shading_cmyk.pdf` **5.499 → 4.931 ms (−10.3%)** on macOS arm64, rendered RGBA SHA-256 `3622a1af…ccd56` unchanged.
- **Direct `bfchar` pair scan for large ToUnicode CMaps** (#1537): `cidfont_cmap_overflow.pdf` text extraction **0.328 → 0.281 ms (−14.3%)** with identical extracted text over fixtures and Tier A corpus.
- **Faster lexer trivia/keyword/name scanning** (#1538): `pages-1000.pages_s` **660 321 → 673 864 (+2.1%)** on macOS arm64 with identical text SHA-256 `1f52059f…688f` and render RGBA SHA-256 `3622a1af…ccd56` over fixtures and Tier A corpus.

### Fixed

- **Compose consecutive `cm` matrices in PDF order** (#1298): consecutive `cm` operators now post-multiply the current matrix (new matrix applied before the CTM); regression covers `q 2 0 0 2 0 0 cm 1 0 0 1 10 0 cm` span x0 10 → 20.
- **Start segments after `h`/`re` at the subpath start** (#1529): a `l`/`c` following `h` or `re` starts a new subpath at the closed subpath's start instead of its last point, restoring the closing edge; three path tests cover `h`/`re` and curves.
- **Resolve indirect image dimensions and bit depth** (#1531): image, image-mask, stencil, soft-mask, JPX and JBIG2 paths resolve indirect `/Width`, `/Height` and `/BitsPerComponent`, fixing valid images that rendered blank.

### Security

- **Avoid eager nested `/Encoding /Differences` array resolution** (#1526): font `/Differences` entries resolve only the element needed, so crafted arrays with missing or repeated references are bounded without error or O(n) fan-out.
- **Cap `/ActualText` strings** (#1527): marked-content `/ActualText` strings are capped at 4096 bytes before UTF-16 decoding, refusing oversized direct strings and UTF-16 payloads.
- **Cap aggregate optional-content configuration entries** (#1528): optional-content `/Configs` arrays aggregate the 4096-entry bound across configurations even when they share indirect `/ON`/`/OFF` arrays.

Individual PRs are green; combined release gate and corpus/wasm render histories run at the 1.79.1 cut.

## [1.79.0] — 2026-12-24

### Added

- **Wave-24 PDF 2.0 navigation and structure validation** (#1525): five bounded clause groups applied through the PDF/A-1b/2b/3b/4 profiles — `pdf2-outline` (outline `/Title`, `/Parent`, `/Count`; §12.3.3), `pdf2-destination` (explicit destination arrays and fit-type argument counts; §12.3.2.2), `pdf2-action-dictionary` (action `/S` and `/Next` shape; §12.6.2), `pdf2-page-transition` (page `/Trans` style and timing; §12.4.4) and `pdf2-name-tree` (name-tree `/Names`, `/Limits`, `/Kids`; §7.9.6). Ten generated clean/damaged fixtures via `make_pdfa_validation14.py`, CLI text/JSON tests, and `docs/plans/validation.md` progress.
- **Wave-24 structured action authoring** (#1530): five non-breaking action capabilities — form actions (`SubmitForm`, `ResetForm`, `ImportData`) in `ActionDetail`; field `/A` read/write (`Document::form_field_action`, `set_field_action`/`clear_field_action`); link `/A` authoring (`add_link_annotation_with_action`, `set_link_action`/`clear_link_action`); outline `/A` read/authoring (`outline_actions`, `ActionOutlineEntry`, `set_outlines_with_actions`); and `/SetOCGState` with `OcgStateChange` and declared-OCG validation. CLI and wasm parity with `check-wave24.mjs`; existing public `OutlineItem`/`OutlineEntry`/`Action` layouts unchanged.

### Performance

- **Faster `/ToUnicode` CMap parsing for large CMap streams** (#1532): tighter keyword/hex scanning and reserved buffers cut the corpus text pass median from **32 844 → 36 004 pages/s (+9.6%)** over three interleaved `PDF2_CORPUS=corpus/tier-a pdf2-bench --runs 7` pairs on macOS arm64, with identical extracted-text SHA-256 `1f52059f…688f` and unchanged fixture allocations.

Individual PRs are green; combined release gate and corpus/wasm render histories run at the 1.79.0 cut.

## [1.78.1] — 2026-12-24

### Performance

- **Use the simple-font run path for ASCII-identity ToUnicode maps** (#1508): `/ToUnicode` records when printable ASCII maps to itself; the simple-font decoder uses the `printable_run` slice path for those maps. On a 1 000 000-byte ASCII string with WinAnsi font and identity ToUnicode CMap, `extract_text`, macOS arm64 release (5 alternating 1s pairs, identical hash `b47bebe4…`): **6.154 -> 1.326 ms (4.64x)**.
- **Expand two-byte bfrange destinations as UTF-16 code units** (#1511): inline `Text` builder and `u16` code unit expansion replace byte-vector decoding/increment per code. On a 60 000-mapping `/ToUnicode` `bfrange`, `open` + `extract_text`, macOS arm64 release (5 alternating 1s pairs, identical hash `af63fc4c…`): **0.778 -> 0.547 ms (1.42x)**.
- **Slice ASCII `search_matches` hits by byte range** (#1516): avoids `chars().skip` per match when slicing hit text. On a 20 000-char line with 20 000 matches, macOS arm64 release (5 alternating 1s pairs, identical hash `c88cd42d…`): **4.778 -> 0.790 ms (6.05x)**.

### Fixed

- **Treat null action entries as absent** (#1509): action dictionaries with null entries (for example `/Hide /H null`) take their defaults instead of producing `Other("hide")`.
- **Refuse non-numeric CID font widths** (#1510): malformed `/W` entries such as `/W [1 2]` now return `Error::Malformed` instead of silently becoming zero widths.
- **Resolve indirect Type 3 subtype and font matrix entries** (#1515): text extraction now resolves indirect `/Subtype` and `/FontMatrix` entries for Type 3 fonts, preserving the documented advances.

### Security

- **Bound GoToR destination resolution** (#1512): action destination entries use shallow resolution so crafted direct arrays cannot trigger eager recursive resolution; two adversarial tests cover the surfaces.
- **Bound font, form and CMap entry resolution** (#1513): text-extraction font, Form XObject and CMap entries use shallow resolution; fourteen adversarial tests cover direct-array cases.
- **Bound trailer and linearization resolution** (#1514): trailer identifiers and linearization entries use shallow resolution; five adversarial tests cover crafted arrays.

Individual PRs are green and preserve existing output; combined release gate and corpus/wasm render histories run at the 1.78.1 cut.

## [1.78.0] — 2026-12-24

### Added

- **Wave-22 PDF/A and annotation conformance checks** (#1499): five new checks integrated into PDF/A-2b/3b/4 validation — `pdfa-signature-subfilter` (§6.4.3), `pdfa-appearance-bbox` (normal appearance `/BBox`), `pdf2-annotation-opacity` (`/CA` in 0..1), `pdf2-annotation-popup` (`/Popup` targets and reciprocal `/Parent`) and `pdf2-annotation-reply` (`/IRT` target and `/RT` restricted to `/R`/`/G`). Ten generated clean/damaged fixtures via `make_pdfa_validation13.py`, CLI text/JSON tests and docs/plans updates.
- **Wave-22 form, AcroForm and annotation authoring** (#1500): five features — push-button field creation (`PushButtonSpec`, `MutableDocument::add_push_button_field`, CLI/wasm); text-field flag authoring for `/Ff` bits 21/23/24 (`set_field_file_select`, `set_field_do_not_spell_check`, `set_field_do_not_scroll`, CLI `set-field-flag`, wasm); AcroForm default `/DA` and `/Q` read/write (CLI `set-form-defaults`, wasm); annotation `/RD` rectangle differences read/write; and FreeText `/DA`, `/Q`, `/IT`, `/CL` details read/write (CLI `set-annotation-details`, wasm). Combined wasm budgets stepped from fresh CI measurements with dated docs notes.

### Performance

- **Precompute RGB whole-image downscale tables** (#1505): a precomputed column-to-cell map, integer `u64` sample accumulation and bounded per-count RGB finalise lookup tables speed 8-bit `/DeviceRGB` whole-image downscales. On a 1500x1500 RGB image with colour-key `/Mask` rendered at 750x750, macOS arm64 release (5 alternating 1s pairs, identical canvas hash `fbda2690…`): **21.048 -> 14.538 ms (1.45x)**.

Individual PRs are green and preserve existing output; combined release gate and corpus/wasm render histories run at the 1.78.0 cut.

## [1.77.1] — 2026-12-24

### Performance

- **Cache search match advance bounds** (#1501): precompute a match advance-prefix table so `search_matches` performs O(N) work per line instead of O(M*N). On a 20 000-char line with 20 000 matches, macOS arm64 release (5 alternating 1s pairs, identical hash `c1a9c4c9…`): **301.853 -> 4.767 ms (63.3x)**.
- **Skip per-character advances in search spans** (#1503): geometry-only spans no longer compute per-character advances. On a 1 MB ASCII line with `/Widths`, `Document::search`, macOS arm64 release (5 alternating 1s pairs, identical hash `bcc91e96…`): **8.549 -> 5.086 ms (1.68x)**.
- **Slice ASCII search hits by byte range** (#1504): removes `chars().skip` per hit from ASCII `Document::search`. On 20 000 hits on one 20 000-char line, macOS arm64 release (5 alternating 1s pairs, identical hash `7ac728bd…`): **7.465 -> 0.926 ms (8.1x)**.

### Fixed

- **Refuse non-number annotation dash entries** (#1495): `/BS /D` and `/Border` dash arrays with non-number entries are now malformed instead of silently shortening the pattern; the existing 4096-entry truncation contract is preserved.
- **Decode named-destination keys and string destinations** (#1498): named-destination lookup compares decoded PDFDocEncoding/UTF-16BE key text and decodes string `/Dest` values, so displayed names resolve consistently.
- **Accept an integer thread index in `/Thread` actions** (#1502): Table 209 allows `/Thread /D` to be an integer index into `/Threads`; it now parses as `Action::Thread` instead of `Action::Other("thread")`.

### Security

- **Bound page-tree and page-box resolution** (#1493): page-tree `/Rotate`/`/Type` and page box entries use shallow resolution so crafted direct arrays cannot trigger eager recursive resolution; nine adversarial tests cover the surfaces.
- **Bound catalog entry resolution** (#1494): `/OutputIntents`, `/Requirements`, page/catalog `/PieceInfo` and the metadata probe use shallow resolution; eleven adversarial tests cover direct-array cases.
- **Bound transparency detection resolution** (#1497): `page_uses_transparency` reads `/Group`, `/ExtGState`, `/XObject`, `/CA`/`/ca`, `/BM`, `/SMask` and group `/S` via shallow resolution; twelve adversarial tests cover the surfaces.

Individual PRs are green and preserve existing output; combined release gate and corpus/wasm render histories run at the 1.77.1 cut.

## [1.77.0] — 2026-12-24

### Added

- **Wave-21 PDF 2.0 conformance checks** (#1483): five new checks wired into shared PDF/A-2b/3b and PDF/A-4 validation — `pdf2-page-labels` (§12.4.2), `pdf2-form-field-name` (§12.7.3.2), `pdf2-choice-options` (§12.7.4.4), `pdf2-stream-filter` (§7.3.8.2) and `pdf2-annotation-quadpoints` (§12.5.6.5). Ten generated clean/damaged fixtures via `make_pdfa_validation12.py`, CLI text/JSON tests and docs/plans updates.
- **Wave-21 form, annotation and attachment authoring** (#1490): five features — signature field creation (`SignatureFieldSpec`, `MutableDocument::add_signature_field`, CLI/wasm); annotation `/Rotate` read/write (`page_annotation_rotations`/`set_page_annotation_rotation`, CLI/wasm); annotation `/MK` appearance characteristics read/write; embedded-file `/Subtype` and `/Params` read/write (`AttachmentParameters`, CLI `set-attachment-params`, wasm parity); and annotation `/QuadPoints` authoring (`set_page_annotation_quad_points`, CLI `set-annotation-properties`, wasm `setAnnotationQuadPoints`). Budgets for the combined wasm build stepped from fresh CI measurements with docs notes.

### Performance

- **Build encoding CMap mappings in bulk** (#1491): collect `begincidchar` mappings in reading order, skip sorting when already ordered, collapse duplicates keeping the last value, and build the `BTreeMap` in bulk while keeping `MAX_MAPPINGS` semantics. On a crafted 60 000-mapping encoding CMap, `EncodingCMap::parse`, macOS arm64 release (5 alternating 1s pairs, identical hash `8a223427…`): **4.890 -> 1.991 ms/parse (2.46x faster)**. CMap tests, clippy, fmt and lines pass.

Individual PRs are green and preserve existing output; combined release gate and corpus/wasm render histories run at the 1.77.0 cut.

## [1.76.1] — 2026-12-24

### Performance

- **Decode 2-byte ToUnicode mappings in one pass** (#1484): reuse the shared hex-digit table for `/ToUnicode` nibbles, decode two-byte destination codes directly, pack through a table and skip sorting when mappings are already ordered. On a 60 000-entry `/ToUnicode` PDF, `Document::open` + `extract_text`, macOS arm64 release (5 alternating 1s pairs, identical hash `af63fc4c…`): **1.764 -> 1.388 ms (1.27x)**.
- **Reuse the normal-blend byte lookup table across translucent rectangle rows** (#1487): translucent normal-filled rectangle runs of 64 pixels or more reuse one `NormalByteLut` across rows. On a 400x400 page with twelve `/ca 0.5` full-page rectangles at scale 2.0 (800x800), macOS arm64 release (5 alternating 1s pairs, identical canvas hash `a197ed95…`): **15.230 -> 8.215 ms/render (1.85x)**.
- **Add an ASCII fast path for search folding** (#1489): `fold_with_origin` now uses an ASCII fast path for `Document::search`. On a one-page PDF with a 1 000 003-byte ASCII literal and a needle at the end, macOS arm64 release (5 alternating 1s pairs, identical result hash `277466d6…`): **5.993 -> 4.612 ms (1.30x)**.

### Fixed

- **Avoid oversized glyph-name encoding panic** (#1485): an oversized underscore-joined glyph name computed the wrong `encode_utf8` capacity and panicked; the capacity check now refuses it cleanly and the regression pins the case.
- **Refuse malformed form `/Opt` entries** (#1486): scalar or array entries that are not valid option strings were silently skipped and resolution errors swallowed; the parser now rejects them as malformed while moving the parser into `src/form_choice_options.rs`.
- **Refuse non-number `/QuadPoints` entries** (#1488): non-numeric entries were silently skipped, shifting coordinate pairings; they now return `Error::Malformed` with a regression test.

### Security

- **Bound form choice and widget array resolution** (#1478): choice `/I`, `/V`, `/DV`, choice option values and widget `/MK` colour arrays use shallow resolution so crafted nested arrays cannot trigger eager recursive resolution; four adversarial tests cover the surfaces.
- **Bound annotation measurement and attachment resolution** (#1479): page/annotation `/Measure`, `/Type`, `/Subtype`, `/R`, `/Annots` and file-attachment `/EF` reads use shallow resolution; six adversarial tests cover direct arrays.
- **Bound geospatial measure resolution** (#1481): `/Measure`, `/Subtype`, `/GCS`, `/DCS`, coordinate-system dictionaries and numeric arrays, `/PDU` and entries use shallow resolution; seven adversarial tests cover crafted arrays.

Individual PRs are green and preserve existing output; combined release gate and corpus/wasm render histories run at the 1.76.1 cut.

## [1.76.0] — 2026-12-24

### Added

- **Wave-20 PDF/A conformance checks** (#1472): five new profile clauses — `pdfa-output-intent-class` checks the output-intent ICC profile class is `prtr`/`mntr`; `pdfa-page-transparency` requires transparent pages to declare `/Group /CS` without a PDF/A output intent; `pdfa-annotation-blend` requires annotation `/BM` to be an ISO 32000 blend mode; `pdfa4-perms-docmdp` permits only `/DocMDP` in PDF/A-4 `/Perms`; and `pdfa4-output-intent-count` allows at most one PDF/A output intent. Ten generated clean/damaged fixtures via `make_pdfa_validation11.py`, CLI text/JSON tests and docs/plans updates.
- **Wave-20 annotation, form, metadata and attachment APIs** (#1476): five features — squiggly, caret and redact annotation authoring with generated appearances and CLI/wasm bindings; form reset-to-defaults (`reset_form_field`/CLI/wasm) restoring `/DV` values and button states; document-level `/PieceInfo` read/write (`Document::document_piece_info`, `MutableDocument::set_document_piece_info`/`clear_document_piece_info` and `DocumentBuilder` parity) with application last-modified dates and private payloads; embedded-file rename (`rename_attachment`) updating `/F`/`/UF` and name-tree keys atomically; and XMP keywords/language metadata editing (`set_xmp_keywords`/`set_xmp_language` and extended metadata extras) with CLI/wasm parity. `/Info`/XMP synchronization and all malformed/oversized inputs are refused atomically.

### Performance

- **Remove quadratic work from positioned text search** (#1482): `Line` now tracks character data and a left-folded advance prefix so positioned text search no longer recounts and re-sums the line per character. On a one-page PDF with 16 000 `(A) Tj` runs on one line, `Document::search("A")`, macOS arm64 release, 5 alternating 1s pairs: **105.304 -> 4.195 ms/render (25.1x faster)**; identical output hash `66a114ed…`. Content/text extraction tests, clippy, fmt and lines pass.

Individual PRs are green and preserve existing output; combined release gate and corpus/wasm render histories run at the 1.76.0 cut.

## [1.75.1] — 2026-12-24

### Performance

- **Decode ASCII85 groups in a tight loop with output sizing and `z` runs** (#1474): the fast group path skips per-byte dispatch, sizes the output from the stream, and handles `z` shorthand runs in bulk while preserving all limit and error behavior. On macOS arm64 release with crafted 16 MiB streams (1s alternating runs, identical hashes): digits **5.93 -> 4.40 ms (1.35x)**, digits with newlines **5.98 -> 4.89 ms (1.22x)**, `z` runs **19.78 -> 6.68 ms (2.96x)**.
- **Decode 1-byte-per-pixel Paeth rows in the pixel loop** (#1475): route `bpp == 1` PNG filter-4 rows through the typed pixel loop instead of the generic byte loop. On a crafted 2400x4800-byte filter-4 stream on macOS arm64 release (alternating pairs, identical FNV hash `83f0c866…`): **45.18 -> 27.66 ms (1.63x)**.
- **Pack encoding CMap hex tokens in one pass** (#1477): reuse the digit lookup table and pack adjacent hex pairs without the per-byte token loop. On a crafted 16 MiB CMap hex stream on macOS arm64 release (alternating pairs, identical token hash `06e6080f…`): **89.41 -> 32.69 ms (2.74x)**.

### Fixed

- **Expose choices and selections only for choice fields** (#1470): `Field::choices` and `Field::selected_indices` now respect `FieldKind`, so `/Opt` and `/I` on text or button fields return empty lists instead of being reported as choices.
- **Read `/Parent` as a popup link only on Popup annotations** (#1471): `Document::page_annotation_popups` no longer reports a Widget's form-field `/Parent` as a popup link; it reads `/Parent` only for `/Subtype /Popup` annotations.
- **Refuse odd-length `/QuadPoints` arrays** (#1473): annotation `/QuadPoints` arrays whose coordinate count is not a multiple of eight are rejected as malformed instead of silently dropping the trailing coordinate.

### Security

- **Bound catalog scalar and viewer boundary preference resolution** (#1467): catalog `/Lang`, `/PageMode`, `/PageLayout`, `/Version` and viewer boundary preference reads use shallow resolution so crafted direct arrays cannot trigger eager recursive resolution and cloning; six adversarial tests cover the surfaces.
- **Bound outline and action entry resolution** (#1468): outline item `/Title`, `/F`, `/Count` and GoTo action `/S` reads resolve only top-level references; four adversarial tests cover direct-array cases.
- **Bound page attribute resolution** (#1469): page `/Group`, `/Metadata`, `/LastModified`, `/UserUnit`, catalog `/Metadata` and page-tree `/Count` reads use shallow resolution; nine adversarial tests cover crafted direct arrays.

Individual PRs are green and preserve existing output; combined release gate and corpus/wasm render histories run at the 1.75.1 cut.

## [1.75.0] — 2026-12-24

### Added

- **Wave-19 authoring: attachments, stamps, field renaming, named destinations and page organization** (#1453): five features — FileAttachment annotation read/author (`Document::file_attachment_annotations`, `MutableDocument::add_file_attachment_annotation`, CLI `add-file-attachment`/`attachment-annotations`, wasm `addFileAttachmentAnnotation`/`fileAttachmentAnnotations`); Stamp annotation authoring with validated names and a generated framed label appearance (CLI `add-stamp`, wasm `addStampAnnotation`); form field renaming with overlay-aware tree traversal, descendant renaming, collision refusal and a 65,536-node visited-node cap including anonymous `/Kids` (CLI `rename-form-field`, wasm `renameFormField`); single named-destination set/remove preserving other entries and migrating legacy `/Dests` into `/Names /Dests` (CLI `set-named-destination`/`remove-named-destination`, wasm `setNamedDestination`/`removeNamedDestination`); and page organization CLI `insert-page`/`duplicate-page`/`move-page`.
- **Wave-19 conformance: PDF/A cmap and OCG checks, ActualText extraction and AGL glyph names** (#1460): five features — `pdfa-truetype-cmap` verifies embedded TrueType sfnt table directories carry `cmap`; `pdfa-truetype-cmap-encoding` checks cmap encoding records against the symbolic flag; `pdfa-ocg-name` requires non-empty optional-content group `/Name` and permits only `/View`/`/Design` `/Intent`; text extraction emits `/ActualText` even when the marked-content sequence paints no text operator while keeping sequences nested inside `/Artifact` hidden; and `/Differences` glyph names follow the Adobe Glyph List algorithm for alternate suffixes, underscore-joined ligatures and `uniXXXX`/`uXXXX` names. Clean/damaged generated fixtures and CLI text/JSON tests cover the PDF/A clauses; the crop-box golden and demo behavior are unchanged.

### Performance

- **Decode PDF hex strings through a digit lookup table** (#1465): replaces per-digit range matching in `hex_value` and the lexer's hex-string fast path with a 256-entry table while preserving whitespace, terminator, odd-nibble and malformed cases. On macOS arm64 release, parsing a single 16 777 216-digit hex string producing 8 388 608 bytes (1-second alternating runs, 4 pairs): **13.1 -> 9.57 ms/parse (1.37x faster)**; output length and FNV hash identical (`8a3777e2…`). Lexer and filter tests, clippy, fmt and lines pass.

Individual PRs are green and preserve existing output; combined release gate and corpus/wasm render histories run at the 1.75.0 cut.

## [1.74.1] — 2026-12-24

### Performance

- **Decode LZW entries from contiguous output slices** (#1461): dictionary entries are copied with `extend_from_within` instead of walking a prefix/suffix chain per code. On macOS arm64 release with a 205 437-byte LZW stream producing 6 300 000 bytes (1s alternating runs, 5 pairs): **7.70 -> 1.45 ms/decode (5.3x)**; output length and FNV hash identical (`ec36fe12…`). Filter, bounds, no_std and clippy checks pass.
- **Allocate RunLength output at its exact size** (#1462): a header pass sums literal and repeat runs before decoding, avoiding repeated growth and copying. On 6 400 000-byte outputs on macOS arm64 release (1s alternating runs, 3 pairs): literal runs **0.618 -> 0.173 ms/decode (3.5x)**, repeat runs **0.595 -> 0.160 ms/decode (3.7x)**; identical lengths and hashes (`d0e01d35…`, `fae60759…`).
- **Decode ASCIIHex digit pairs through a lookup table** (#1463): a 256-entry table replaces per-digit range matches on the hot path while preserving whitespace, terminator, odd-nibble and malformed-byte behavior. On 16 777 216 hex digits producing 8 388 608 bytes (1s alternating runs, 4 pairs, macOS arm64 release): **9.75 -> 5.71 ms/decode (1.71x)**; identical length and hash (`8a3777e2…`).

### Fixed

- **Null annotation border style entries are absent** (#1442): `Document::page_annotation_border_styles` now treats `/BS null`, indirect null `/BS`, and `/BS << /W null >>` as missing entries instead of malformed values.
- **Resolve indirect and null soft-mask entries** (#1454): ExtGState `/SMask` resolves indirect `/S` and `/BC` entries, follows `/TR` chains, and applies Table 58 defaults for null `/S`, `/BC` or `/TR`.
- **Resolve indirect XObject subtype and matrix entries** (#1458): renderer and text extraction resolve indirect `/Subtype` and `/Matrix` entries so indirect Form XObjects run at the specified transform.
- **Null annotation geometry entries are absent** (#1459): `/InkList null` and direct or indirect null `/Vertices` now report an empty geometry list instead of failing the page geometry call.

### Security

- **Bound destination entry resolution** (#1455): named-destination, destination-array, outline and embedded-file readers use shallow resolution so crafted direct arrays cannot trigger eager recursive resolution and object cloning; six adversarial regressions cover the surfaces.
- **Bound document-part resolution** (#1456): `/DPartRoot` and walked part values use shallow resolution rather than eagerly resolving direct arrays; three adversarial regressions cover malformed trees.
- **Bound metadata resolution** (#1457): `/Info`, `/MarkInfo` and `/Extensions` dictionary and entry reads resolve only top-level references; seven adversarial regressions cover crafted arrays and dictionaries.

Individual PRs are green and preserve existing output; combined release gate and corpus/wasm render histories run at the 1.74.1 cut.

## [1.74.0] — 2026-12-23

### Added

- **Wave-18 authoring: page import, path annotations and catalog version** (#1444): five features — `MutableDocument::import_page` deep-copies a page's object graph with reference remapping, inherited geometry and atomic rollback (CLI `import-page`, wasm `importPage`); Ink annotation authoring (`/InkList`, generated appearance; CLI `add-path-annotation --kind ink`, wasm `addInkAnnotation`); Polygon and Polyline annotation authoring (`/Vertices`, `/IC`, generated appearances); an annotation geometry read model (`Document::annotation_geometry`, `AnnotationGeometry`, wasm `annotationGeometry`); and catalog `/Version` authoring on `MutableDocument` and `DocumentBuilder` (`set_catalog_version`/`clear_catalog_version`). Core, renderer, CLI and wasm bindings with docs and tests.
- **Wave-18 PDF/A validation: Type 3 fonts, font programs, black generation, annotation dictionaries and form fields** (#1445): five new clause groups — `pdfa-type3-font` (Type 3 entries and colour/image-free glyph procedures), `pdfa-font-program` (embedded program format matches Type 1 / TrueType / CIDFontType0/2 subtype), `pdfa-black-generation` (ExtGState `/BG`/`/BG2`/`/UCR`/`/UCR2` prohibition), `pdfa-annotation-dict` (required `/Subtype` name and four-number `/Rect`), and `pdfa-form-field` (valid or `/Parent`-inherited `/FT` type). Ten generated fixtures and CLI text/JSON tests.
- **Wave-18 rendering, extraction and filter conformance** (#1447): extraction ignores non-stream `/ToUnicode` values (`/Identity-H` is not a map; encoding characters remain extractable); stream `/Mask` stencils declared `/ImageMask true` (or no colour space, 1-bit) decode as one-bit DeviceGray stencils; indirect tiling-pattern `/Resources` are resolved before running the cell; indirect `/ExtGState /Font` sizes are resolved; ASCII85 `z` shorthand is capped while expanding. Four generated fixtures, docs and baseline updated.

### Performance

- **Drop redundant copies in filter-chain and predictor decoding** (#1446): removes the dead chain payload copy and the predictor-1 clone. On macOS arm64 release (7-run medians): `corpus.alloc_bytes` **3 404 340 → 3 225 407 (-5.3%)**, allocations 5 397 → 5 350; `fixtures.alloc_bytes` 2 350 322 → 2 343 057, allocations 17 034 → 17 012; `big-image.pdf` stream decode 13.67 → 13.44 ms; exact stream hash and all 177 fixture render PNG hashes unchanged.
- **Decode and fetch cached streams without cloning payloads** (#1449): stream accessors read cached payloads under `with_object` and direct unencrypted streams decode without cloning or rebuilding filter dictionaries. On the same workload (7-run medians): `corpus.allocations` **5 397 → 5 249 (-148)**, `corpus.alloc_bytes` **-49 883 (-1.47%)**; `fixtures.allocations` 17 034 → 17 006; `big-image` stream-data 13.590 → 13.555 ms, `cmykjpeg.pdf` render 7.587 → 7.513 ms; all 177 fixture render PNG hashes identical.

Individual PRs are green and preserve existing output; the combined release gate and corpus/wasm render histories are pending the 1.74.0 cut.

## [1.73.0] — 2026-12-23

### Added

- **Wave-17 rendering and extraction conformance** (#1419): five features — Form XObject text extraction follows `/Subtype /Form` with `/Matrix`, `/Resources` inheritance, depth caps and per-form line spacing; indirect ExtGState parameters (`/ca`, `/CA`, `/BM`, `/LW`, `/LC`, `/LJ`, `/ML`, `/FL`, `/D`) resolve indirect objects; DCT `/SMask` `/Matte` un-blends grey, RGB and plain CMYK samples (YCCK+matte reported by name); ligature glyph names (`ff`, `ffi`, `ffl`, `st`, `longs`, `longst`) resolve to Unicode in `/Differences`; terminal `/CCITTFaxDecode` after byte filters is supported in ordered and owned streams. Four generated fixtures (`form-text.pdf`, `extgstate-indirect.pdf`, `dct-matte.pdf`, `fax-chained.pdf`) and regressions cover each.
- **Wave-17 authoring: document parts, article threads and optional content** (#1420): `DocumentPartEntry` + `set_document_parts`/`clear_document_parts` author `/DPartRoot` `/DPart` hierarchies; `Document::article_threads` reads `/Threads` `/F`/`/I` metadata and circular `/N` bead chains; `set_article_threads`/`clear_article_threads` write thread/bead dictionaries and page `/B` arrays; `OptionalContentGroupSpec` adds/updates/removes `/OCGs` with `/Name`/`/Intent`/default visibility; `OptionalContentConfiguration` reads and writes `/OCProperties /Configs` and `/D /AS`. CLI `edit-document-organization` and wasm bindings/`check-wave17.mjs` expose parity; combined wasm package budgets stepped to 1328/1470 KiB with dated runner measurements.
- **Wave-17 PDF/A validation: font widths, .notdef, trailing data and ToUnicode** (#1416): four new clause groups `pdfa-font-widths` (simple-font `/FirstChar`/`/LastChar`/`/Widths` presence and length, standard-14 exempt), `pdfa-notdef` (text-showing operators referencing `.notdef`), `pdfa-trailing-data` (data after the last `%%EOF` beyond one optional EOL for PDF/A-1/2/3) and `pdfa-tounicode` (PDF/A-4 `/ToUnicode` values non-zero and not U+FEFF/U+FFFE). Nine generated clean/damaged fixtures, CLI text/JSON tests and ledger/objective updates; reactor baseline re-recorded (`fixtures.alloc_bytes` 2,348,762 → 2,465,384, `fixtures.allocations` 17,028 → 18,043).

### Performance

- **Specialize direct RGB mesh triangles** (#1443): mesh shading paints direct RGB triangles through a specialized path. On macOS arm64 release (800 renders/process, 5 alternating pairs, medians): `mesh-shading.pdf` pages 1-5 at scale 1.0 **0.6584 → 0.5280 ms (-19.8%)**; 354 fixture-scale renders have identical FNV hashes (SHA-256 `39315838…`).

Individual PRs are green and preserve existing output; the combined release gate and corpus/wasm render histories run at the 1.73.0 cut.

## [1.72.2] — 2026-12-23

### Performance

- **Sum uniform downscales four cells at a time** (#1432): image downscale reduction sums four uniform cells per step. On macOS arm64 release (3 alternating pairs, 800 renders/process, medians): `big-image.pdf` **1.4704 → 1.2644 ms (-14.0%)**; all 472 fixture renders have identical FNV hashes (SHA-256 `1b2d2671…`), focused `big-image` hash `4de578ecdffcc29d` unchanged.
- **Decode ASCIIHex digit pairs in one step** (#1433): the ASCIIHex decoder moves to `src/filter/ascii.rs` and converts digit pairs in one pass. Crafted 16.8 MB PDF with one `/ASCIIHexDecode` stream of 16,777,216 digits → 8 MiB: **39.68 → 22.88 ms (1.73×, -42.3%)**; output SHA-256 `7161d863…` unchanged; filter tests and no_std build pass.
- **Decode hex strings in digit pairs** (#1439): the lexer decodes PDF hex-string digit pairs in one step. Crafted 16.8 MB PDF with one 16,777,216-digit hex string → 8 MiB text: **35.21 → 23.50 ms (1.50×, -33.3%)**; exact text SHA-256 `85363eca…` and all 182 committed fixture text/span/page-content outputs (`85150987…`) unchanged.
- **Skip glyph outline segments that cross no sub-scanline** (#1440): glyph-edge bucketing drops segments outside every active sub-scanline. `book.pdf` page 1 at scale 1.0 (`render_page_number`, 400 renders/process, 5 alternating pairs, medians): **1.9673 → 1.7860 ms (-9.2%)**; 354 fixture-scale renders have identical FNV hashes (SHA-256 `39315838…`).

### Fixed

- **Map WinAnsiEncoding 0xA0 and 0xAD to space and hyphen** (#1423): Annex D.2 Table D.2 note 5 repeats `space` at 0xA0 and `hyphen` at 0xAD; extraction previously produced U+00A0/U+00AD. Regression `win_ansi_nbsp_hyphen`.
- **Treat a null `/Differences` entry as absent** (#1425): direct or indirect `/Differences null` made `extract_text` fail with `/Differences must be an array` while the renderer used the base encoding; now treated as absent.
- **Decode `/RV` rich text streams in form-field metadata** (#1427): a valid AcroForm text field with `/RV 5 0 R` pointing at a text stream failed `form_field_metadata()` with `Malformed { what: "a form field metadata entry is not a string" }`; `/RV` now accepts and decodes streams (§12.7.3.3 Table 229) while `/TU`/`/TM`/`/DS` remain string-only.
- **End ToUnicode comments at CR as well as LF** (#1437): the CMap lexer skipped `%` comments only to LF, so a CR-terminated comment swallowed the next `beginbfchar` section and extraction returned empty; CR/LF/CRLF are now end-of-line markers.
- **Resolve indirect scalar `/DecodeParms` values** (#1438): `/DecodeParms << /Predictor 5 0 R /Columns 6 0 R ... >>` read `/Predictor` as absent and returned predictor-coded rows raw; indirect scalar entries (integer, real, boolean, name, null) now resolve without cloning arrays/streams.
- **Treat null ExtGState entries as absent and resolve indirect blend modes** (#1441): `/ca null`/`/CA null` reset alpha, and `/SMask null`/`/BM null` skipped later entries in the graphics state; `/BM` array entries held indirectly are now resolved and the first recognized mode selected (11.6.3).

### Security

- **Read collection entries without eager array resolution** (#1421): `/Collection`, `/Sort`, `/Schema`, schema dictionaries and scalar collection entries use `Document::resolve_shallow`, refusing direct arrays in place; 3 crafted-input regressions.
- **Read additional-actions dictionaries without eager array resolution** (#1424): `/AA` and trigger values (`/WC`, `/WS`, `/DS`, `/WP`, `/DP`, catalog/page) use `resolve_shallow`; 4 crafted-input regressions.
- **Read page label trees without eager array resolution** (#1430): `/PageLabels`, `/Nums`, `/Kids`, `/P`, `/S` and `/St` use `resolve_shallow`; 7 crafted-input regressions.
- **Read structure tree entries without eager array resolution** (#1431): `/StructTreeRoot /S`, `/Alt`, `/ActualText`, `/Lang` and `/MarkInfo /Marked` use `resolve_shallow`; 3 crafted-input regressions.
- **Read scalar form-field entries without eager array resolution** (#1434): `/T`, `/FT`, `/Ff`, `/DA`, `/Q`, `/MaxLen`, `/Subtype`, `/TU`, `/MK` and widget candidates use `resolve_shallow`, with direct `/MK` colour arrays length-checked before resolution; 4 crafted-input regressions.
- **Read reply and detail annotation entries without eager array resolution** (#1435): annotation `/RT` and `/F` use `resolve_shallow`; 2 crafted-input regressions.

Individual PRs are green with exact hashes/regressions; the combined release gate and render histories are pending the 1.72.2 cut (~20:39 CET slot).

## [1.72.1] — 2026-12-23

### Performance

- **Decode LZW streams with fixed prefix/suffix tables** (#1415): `LZWDecode` uses fixed-size prefix and suffix tables instead of per-code dynamic maps. Crafted 8 MiB LZW stream, median of 7 runs on macOS arm64 release: **70.18 → 33.52 ms (2.09×)**, output SHA-256 `0eb6fb4d…` unchanged.
- **Index `/ToUnicode` one-byte mappings directly** (#1417): simple-font one-byte ToUnicode maps use a direct lookup table. Crafted 4 MiB `Tj` extraction: **85.99 → 28.53 ms (3.01×)**, output SHA-256 `9fca719d…` unchanged.
- **Bulk-build cross-reference stream maps** (#1418): cross-reference streams share the classic `XrefBuilder` and decode `[1 4 2]`/`[1 3 1]`/`[1 2 1]` rows in bulk. Crafted 65k-object xref-stream PDF: **7.46 → 4.67 ms (1.60×)**, output SHA-256 `92998b3c…` unchanged; filter/xref-stream and lib tests pass, local wasm smoke measured WASI 299,981 B (budget stepped to 300 KiB with dated note).

- **Composite transparency groups row-wise** (#1426): `Canvas::composite_group` performs exact Normal compositing over two row slices instead of per-pixel `blend_rgb_untouched`. macOS arm64 release, 6000 renders/process, 3 alternating pairs (medians): `group-blend.pdf` **0.0703 → 0.0544 ms (-22.6%)**; all 472 fixture renders (182 fixtures, scales 1.0/2.0) have identical FNV hashes (hash-list SHA-256 `1b2d2671…`).
- **Write opaque fill runs directly and cache rectangle coverage** (#1428): `fill_rect` caches row coverage across unchanged active sub-scanline counts and writes fully covered opaque masked runs through `write_opaque_pixels`. `soft-mask.pdf` **0.0814 → 0.0557 ms (-31.6%)**, `soft-mask-transform.pdf` **0.1404 → 0.0870 ms (-38.0%)**, `group-blend.pdf` **0.0721 → 0.0667 ms (-7.5%)**; all 472 fixture hashes unchanged.
- **Decode ASCII85 groups in one pass** (#1429): ASCII85 decoding processes groups in one pass with a table. Crafted 10.49 MB PDF with one 10,485,760-digit stream → 8 MiB: **31.15 → 18.09 ms (1.72×)**, output SHA-256 `85222fb3…` unchanged; filter tests and no_std build pass.

Individual PRs are green with unchanged exact-output hashes; the combined release gate and render histories are pending the 1.72.1 cut (quota slot 19:33 CET).

## [1.72.0] — 2026-12-23

### Added

- **Annotation authoring: review state, highlighting, line endings, popups and layer assignment** (#1409): annotation authoring now reads and writes `/State`/`/StateModel` review state, `/H` highlighting mode, `/LE` line endings for Line annotations, `/Popup`/`/Parent` links across annotations with cycle/refusal checking, and `/OC` optional-content assignment validated against `/OCProperties` groups (consumed by the existing optional-content walker). Exposed through `MutableDocument`/`DocumentBuilder`, CLI (`set-annotation-properties`) and wasm getters/setters, with core/CLI/wasm tests and docs.
- **Rendering conformance: OpenType TrueType outlines, optional-content usage, JPX soft masks and Type 1 seac offsets** (#1408): simple and CIDFontType2 fonts with FontFile3 `/OpenType` TrueType outlines render and extract; optional-content `/Usage` `/View`/`/ViewState`/`/OFF` declarations now hide declared groups for annotations and flattening; JPX `/DecodeParms /SMaskInData` 1/2 decode alpha soft masks; Type 1 `seac` glyph-space accent offsets honour `/FontMatrix`. Four generated fixtures and `rendering_w14` regressions cover each feature, and `docs/RENDERING.md` records coverage.
- **PDF/A validation: xref format, indirect objects, stream syntax, inline-image properties and image colour spaces** (#1402): five clause groups check xref keyword/subsection syntax (`pdfa-xref-format`), object/endobj spacing and line endings (`pdfa-indirect-object`), stream/endstream line endings and whitespace (`pdfa-stream-syntax`), inline-image `/Interpolate` and `/Intent` (`pdfa-inline-image-props`), and device colour spaces on Image XObjects and inline images needing matching Default colour space or output intent (`pdfa-image-colour`). Added nine generated clean/damaged fixtures, text/JSON CLI tests, docs/ledger/objective updates and a combined benchmark baseline re-record.

### Performance

- **Skip lookahead work for ordinary integers and content operands** (#1405): the lexer classifies numbers by first byte, advances past trivia for operands and stops scanning number tokens twice; reference-tail detection checks for the single-keyword `R` tail before parsing the generation or scanning the next token. On macOS arm64 release (`pdf2-bench --json --runs 7`, 3 alternating pairs, medians): `fixtures.read_mb_s` **+2.52%**, `fixtures.text_pages_s` **+2.22%**, `fixtures.pages_s` **+1.32%**; `pages-1000.text_pages_s` **+1.78%**; `pages-200.read_mb_s` **+2.22%**, text **+1.42%**; `pages-100.text_pages_s` **+1.67%**; allocations unchanged. A focused operand-heavy probe fell **1.663 → 1.309 ms (-21.3%)**; exact hashes `fixtures` `3f052fca68c99711`, `tier-a` `7e3f71d1cd586b83` and `stream-1mb` `7d1d8f438a010324` are identical and `pdf2-bench --check` passes.

All features and the performance entry preserve existing output; the corpus and wasm render histories record the release point.

## [1.71.2] — 2026-12-23

### Performance

- **Prepare radial shading cones and linear exponential functions** (#1396): radial shading setup now prepares the domain cone and linear exponential function coefficients once per shading instead of per sample. On macOS arm64 release (alternating 4000 renders/process ×3 pairs, medians): `radial-domain.pdf` **0.4707 → 0.3260 ms (-30.7%)**, `shading.pdf` **0.4171 → 0.2964 ms (-28.9%)**; all 148 fixtures at scales 1.0/2.0 (296 renders, FNV-1a 64 hashes) are identical and `pdf2-bench --check` passes within tolerance.
- **Clear only painted rows of reused tile clip masks** (#1400): reused tile clip masks are re-zeroed only over their painted row range rather than the whole mask. On macOS arm64 release (3 alternating pairs, 4000 renders/process, medians): `colour-spaces.pdf` **0.6407 → 0.4665 ms (-27.2%)**, `tiling.pdf` **0.0818 → 0.0460 ms (-43.8%)**, `tiling-negative.pdf` **0.0580 → 0.0307 ms (-47.1%)**; all 296 fixture renders have identical hashes and `pdf2-bench --check` passes.
- **Fast-path opaque group rectangles and full-page clips** (#1406): opaque soft-mask group rectangles and full-page clips now take a direct path while preserving compositing. On macOS arm64 release (3 alternating pairs, 3000 renders/process, medians): `soft-mask.pdf` **0.2492 → 0.1537 ms (-38.3%)**, `rendering-completeness.pdf` **0.5572 → 0.4283 ms (-23.1%)**, `form-group.pdf` unchanged; all 296 fixture renders have identical hashes and `pdf2-bench --check` passes.

### Fixed

- **Keep inherited `/V` and `/DV` when a child entry is null** (#1395): a child field with explicit `/V null` or `/DV null` cleared the value inherited from its ancestor (ISO 32000-2 7.3.9/12.7.3), making `fields()`/`field()` return `None` and `Field::choice_values` empty; a shared `inherit_values` helper now treats null as absent, with three regressions.
- **Map the upper half of StandardEncoding** (#1397): a Type1 font with no `/Encoding` (StandardEncoding) extracted nothing for `<AE B7 A9 F1> Tj`; Table D.2's upper half (0xA1-0xFB) is now populated, extracting `ﬁ•'æ` correctly, with a failing-before regression.
- **Resolve indirect `/BM` names in annotation blend arrays** (#1399): an annotation `/BM [/Unrecognised 6 0 R]` where object 6 is `/Multiply` composited as Normal; `/BM` array entries are now resolved while choosing the first recognised blend mode, matching `Document::page_annotation_blend_modes`, with a renderer regression comparing indirect and direct forms.

### Security

- **Bound action arrays before eager resolution** (#1398): `/Hide /T` direct arrays and `/GoToR /D` were passed to `Document::resolve` before the 4096-entry cap/shape checks, so crafted actions with trailing missing references failed as `Malformed` after resolving/cloning eagerly; arrays are now capped/checked before resolution, `/GoToR /D` reads the first two entries on demand, and scalar action fields use `resolve_shallow`; four crafted-input regressions fail before and pass after.
- **Cap print preference arrays before resolution** (#1401): `/ViewerPreferences /PrintPageRange` and `/Enforce` arrays could be resolved eagerly before their 4096-entry ceilings (and the direct `/ViewerPreferences` array or scalar preferences descended into entries); shape checks and shallow resolution now run before descending, with four crafted-input regressions.
- **Read page property entries without eager array resolution** (#1404): `page_tab_order`, `page_duration`, `page_transition` and transition scalar fields passed direct arrays to `Document::resolve` before shape checks; they now use `resolve_shallow`, with four crafted-input regressions.

All fixes and performance entries preserve output; `cargo gate --full` passes and exact hashes/regressions cover each item.

## [1.71.1] — 2026-12-23

### Performance

- **Scan literal strings and printable runs a word at a time** (#1389): the content lexer processes literal strings and printable runs in 8-byte words instead of byte-by-byte while preserving escapes and token boundaries. On macOS arm64 release (`pdf2-bench --runs 7`, 3 alternating pairs, medians): `stream-1mb.text_pages_s` rose **924 → 3,165 (+242.3%)**, `read_mb_s` **909 → 3,187 (+250.8%)** and `render_pages_s` **+46.1%**, with allocations unchanged; exact hashes for `fixtures` `4ac1a943f179e9ca`, `tier-a` `9e36b3360901f6ec` and `stream-1mb` `7d1d8f438a010324` are identical and `pdf2-bench --check` passes.
- **Consume object tokens without buffering when none is pending** (#1393): the parser now consumes an object token directly when no buffered token is waiting, avoiding a temporary token allocation and copy on the common path. `pdf2-bench --json --runs 7`, 3 alternating pairs, medians: `pages-1000.text_pages_s` **+12.22%**, `read_mb_s` **+8.88%**, `pages_s` **+6.51%**; `pages-200` text **+10.29%**/pages **+10.12%**; `pages-100` text **+7.09%**; `fixtures.pages_s` **+9.30%**, `read_mb_s` **+7.21%**, `text_pages_s` **+6.28%**; allocations unchanged, exact hashes identical.
- **Parse canonical xref table rows and check headers a word at a time** (#1394): canonical cross-reference table rows and header validation now use word-at-a-time parsing. On macOS arm64 release (`pdf2-bench --runs 7`, 3 alternating pairs, medians): `objects-65000.pages_s` **+7.98%**, `read_mb_s` **+9.47%**, `render_pages_s` **+9.88%**, `text_pages_s` **+9.49%**, allocations unchanged and other groups within **-3.56%..+1.0%**; exact hashes `fixtures` `3f052fca68c99711`, `tier-a` `7e3f71d1cd586b83` and `stream-1mb` `7d1d8f438a010324` are identical.

All performance entries preserve output; exact hashes are recorded in the PR bodies and `pdf2-bench --check` passes within tolerance.

## [1.71.0] — 2026-12-23

### Added

- **Interactive form-field creation and removal** (#1392): `MutableDocument` gains `add_text_field`, `add_checkbox_field`, `add_radio_group`, `add_choice_field` and `remove_form_field` with typed specs (`TextFieldSpec`, `CheckboxFieldSpec`, `RadioGroupSpec`, `RadioOption`, `ChoiceFieldSpec`), atomic validation, generated `/AP /N` appearance streams and `/AcroForm` setup. Text fields support flags, `/DA`, `/MaxLen`, `/TU` and `/V`; checkboxes and radio groups generate `/Off` and export-state appearances with `/V`/`/AS` and `/Kids`; choice fields support `/Opt`, `/V`, `/I`, combo/editable/multi-select flags; removal unlinks fields/widgets from `/Fields`, parent `/Kids`, page `/Annots` and `/CO`, prunes empty parents and deletes overlay/base objects. Exposed through CLI (`add-text-field`, `add-checkbox-field`, `add-choice-field`, `add-radio-group`, `remove-form-field`) and wasm (`addTextField`, `addCheckboxField`, `addChoiceField`, `addRadioGroup`, `removeFormField`), with generated fixture and core/CLI/wasm regressions.
- **Rendering conformance: ToUnicode, FontMatrix, glyph names and flatness** (#1391): simple-font `/ToUnicode` extraction now handles multi-character mappings; Type 3 `/FontMatrix` scales `/Widths` into text space for rendering and extraction; Type 1 program `/FontMatrix` scales outlines, curves and advances; single-character Adobe Glyph List names in `/Differences` resolve for rendering and extraction; the ExtGState `i` operator applies `/FL` curve flatness while keeping the 24-step default at `0`. Five generated fixtures and renderer/extraction regressions cover each feature, and `docs/RENDERING.md` records the coverage.
- **PDF/A validation: identification schema, hex strings, font subsets, CID system info and Indexed bases** (#1390): five clause groups check the XMP PDF/A Identification namespace binding (`pdfa-identification-schema`), even/valid hex-string digits (`pdfa-hex-string`), six-letter subset tags and `/FontName` `/BaseFont` agreement (`pdfa-font-subset`), CIDFont Supplement and predefined CMap Registry/Ordering families (`pdfa-cid-system-info`), and Indexed base colour-space restrictions (`pdfa-indexed-base`). Added ten generated clean/damaged fixtures, CLI text/JSON tests, ledger/objective updates and a combined benchmark baseline re-record.

### Performance

- **Summarize first-walk page nodes from the cache** (#1388): `Document::node_summary` now borrows the just-cached page-tree node instead of cloning it back out through `get_object`, classifies direct `/MediaBox`/`/CropBox` arrays in place, and removes `summarize_owned`. On macOS arm64 release (`pdf2-bench --json --runs 7`, 3 alternating pairs, medians): `fixtures.allocations` fell **16,735 → 14,388 (-14.02%)**, `fixtures.alloc_bytes` **-7.05%**, `fixtures.pages_s` **+7.52%**, `fixtures.read_mb_s` **+5.14%**, `pages-1000.allocations` **-2.77%** (-1,000); exact hashes `fixtures` `4ac1a943f179e9ca` and `tier-a` `9e36b3360901f6ec` are unchanged and `pdf2-bench --check` passes.

All features and the performance entry preserve existing output; the corpus and wasm render histories record the release point.

## [1.70.3] — 2026-12-23

### Security

- **Cap PDF/A output-intent validation entries** (#1383): `pdfa2b_output_intent` walked the catalog's direct `/OutputIntents` array without a ceiling (unlike the library reader and sibling checks), resolving and dictionary-cloning every entry, pushing one finding per non-dictionary entry and scanning a `Vec<ObjectId>` per entry (O(n²)). The walk now caps at `MAX_OUTPUT_INTENTS = 4096`, emits the same truncation finding as `output_intent_profiles`, stops before resolving entries past the cap, and tracks shared profile identity in O(1); a crafted 4097-entry PDF regression fails before and passes after.
- **Read composite-font `/W` and `/DescendantFonts` on demand** (#1384): composite Type 0 font parsing passed direct `/W` to `Document::resolve` before validation, recursively cloning every referenced object, and resolved the whole `/DescendantFonts` array although only the first entry is used. `/W` is now read in place with a 4096-entry cap checked before resolution, scalar referenced objects are borrowed through `with_object`, and only the first descendant is resolved; three crafted inline-PDF regressions fail before and pass after.
- **Bound simple-font `/Widths` resolution before eager clones** (#1385): simple-font `/Widths` arrays were passed to `Document::resolve` before entries were read, recursively cloning every referenced object with no ceiling (and the borrowed scalar fast path was uncapped). `content_font::read_simple_widths` now checks the 4096-entry cap before resolution, borrows direct arrays in place and resolves indirect width entries through `with_object`, while the borrowed fast path defers oversized arrays; four crafted inline-PDF regressions fail before and pass after.
- **Read annotation arrays on demand with caps checked first** (#1386): annotation readers resolved direct `/C`, `/IC`, `/QuadPoints`, `/BS /D`, `/Border`, `/BM` and `/Rect` arrays before validating their length/shape, recursively cloning every referenced entry (a crafted annotation repeating a reference could expand quadratically before a cap or shape check). Added `Document::resolve_shallow` for annotation scalar fields; direct numeric arrays are length-checked before resolution, direct dash/border/blend arrays are borrowed in place with entries read on demand, and shape checks run before `/Rect` entry resolution in annotation and widget readers; six crafted-PDF regressions fail before and pass after.

All fixes preserve valid-document behaviour; `cargo gate --full` passes and crafted-input regressions cover each issue.

## [1.70.2] — 2026-12-23

### Fixed

- **Vertical writing ignores horizontal scaling for advances and TJ adjustments** (#1374): vertical CID writing (`/WMode 1`) scaled `/W2`/`/DW2` advances by `Tz` and applied `TJ` adjustments horizontally with `Tz`; under `50 Tz`, `/DW2 -1000` advanced 50 pt instead of 100 pt and `TJ` moved glyphs sideways instead of down the column. `Walker::paint_cid` now applies `horizontal_scale` only to horizontal advances, and `Walker::adjust_text` applies vertical `TJ` along the text matrix `c`/`d` axes; two `vertical_writing` regressions cover both.
- **Order extracted lines by page-space origin under flipped or rotated CTMs** (#1375): `TextInterpreter::ordered_lines` sorted by text-space line origins before the CTM, so pages painted under a flipped or rotated `cm` extracted lines in the wrong visual order (`bottom\ntop`). Lines are now ordered by the page-space origin of `Line::matrix` (text matrix × CTM), descending page-space y then ascending page-space x, with the previous fallback for NaN; flipped-CTM and rotated-CTM regressions cover both.
- **Keep full GoToR and Thread fields in additional-actions JSON** (#1376): `pdf2 additional-actions --json` used a private serializer that dropped `/GoToR` `file`, `page`, `kind`, `name` and `/Thread` `file`, producing output that `set-additional-actions` could not parse back and losing the remote target; the command now uses the shared `action_json_fields` serializer matching `links`/`open-action`, with a full-field regression.
- **Accept TIFF Predictor 2 at every defined sample depth** (#1378): TIFF Predictor 2 was accepted only at `/BitsPerComponent 8`, rejecting valid packed 1/2/4-bit scans and 16-bit samples in both whole-stream and streaming decode with `Malformed { what: "TIFF predictor needs 8 bits per component" }`; ISO 32000-2 Table 10 defines it for 1, 2, 4, 8 and 16 bits. New `filter/tiff.rs` performs horizontal differencing per component at all depths (packed 1/2/4-bit unpacked and repacked, 16-bit big-endian word addition, existing 8-bit fast path), leaving undefined depths such as 3 refused; regressions cover packed, 16-bit and streaming rows.
- **Preserve text-matrix state across q/Q inside text objects in extraction** (#1377): the content extractor did not push/pop `Tm`/`Tlm` on `q`/`Q` inside a text object, while the renderer did; text extraction now saves and restores the text/matrix line state with the graphics state, with a failing-before regression.
- **Resolve indirect `/FirstChar` and `/MissingWidth` in extraction and rendering** (#1379): simple-font `/FirstChar` and `/FontDescriptor /MissingWidth` are legal indirect objects (ISO 32000-2 7.3.7), but the renderer dropped `/Widths` when `/FirstChar` was indirect and the extractor's borrowed path ignored both indirect entries, making span/search boxes and painted advances disagree. Both paths now resolve indirect entries (borrowed fast path falls through when needed), with extractor and renderer regressions.

All fixes preserve existing rendering and extraction output; `cargo gate --full` passes and the corpus/wasm render histories record the release point.

## [1.70.1] — 2026-12-23

### Performance

- **Index scanned text lines by baseline coordinate** (#1371): text extraction replaced its O(lines²) line lookup with a sorted coordinate index built lazily at 8+ lines, preserving earliest-inserted matching-line precedence within `LINE_TOLERANCE` and staying allocation-neutral on single-line pages. On macOS arm64 release (2000-line page, 20 extracts, 3 alternating pairs, medians): sequential paint fell **2.278 → 0.727 ms (-68.1%, 3.1×)** and out-of-order paint **2.130 → 0.895 ms (-58.0%, 2.4×)**; exact output hash `4552aa67fc12c7b8` unchanged in both orders, fixture/page/stream hashes unchanged, and allocations stayed flat (`pages-1000` 44 137 → 44 137, fixtures 17 665 → 17 669).
- **Scan mesh triangles within their row span** (#1372): `paint_mesh` no longer scans the widened triangle bounding box (`min - 2.5 .. max + 3.5`); it scans only pixel centres inside the row span with a 1e-6 rounding margin, skips empty rows, hoists row invariants and checks each vertex once in `row_span`. On macOS arm64 release (5 alternating base/candidate pairs, `mesh-shading.pdf` 5 pages at scale 1.0, 400 reps): median **0.7119 → 0.6650 ms/pass (-6.6%)**, every pair improved; all 183 renderable fixture pages byte-identical at scales 1.0 (`2b2f0e7e…`) and 2.0 (`e453316d…`).
- **Cache glyph device edges and fast-path single-row buckets** (#1373): each glyph's device-space edges are cached per shared `Rc<Glyph>` outline + linear matrix (bounded per thread, reset per page render), adding the pen translation in the same order as `Matrix::apply` and reusing the identical scanline body; single-row active-edge bucketing skips conversion for empty spans. On macOS arm64 release (focused probe on `tests/fixtures/book.pdf`, 800 renders per measurement, 4 alternating pairs): median user CPU **1.710 → 1.615 s** (**2.1375 → 2.0188 ms/render, ~5.6% faster**); canvas FNV-1a hashes identical for all 141 committed fixtures and all 620 `corpus/tier-a` files (`book.pdf` `57cb4bd737a127f4` unchanged). A follow-up (#1380) gates the cache on more than 32 shared-glyph paints per page and keeps unshared outlines on the original polygon path, restoring short-page `pages-100`/`pages-200`/`pages-1000` render throughput to within 10% tolerance (**-2.4% / -1.5% / -4.8%** vs baseline) while retaining the ~6% `book.pdf` win (`57cb4bd737a127f4` unchanged).

All performance entries preserve output; exact hashes are recorded in the PR bodies and `pdf2-bench --check` passes within tolerance.

## [1.70.0] — 2026-12-23

### Added

- **Wave-12 authoring parity: field `/AA`, calculation order, widget `/MK`, optional-content defaults** (#1365): `MutableDocument`/`DocumentBuilder` now author field-level additional actions (`/K`, `/F`, `/V`, `/C`) with modeled-action validation and atomic refusals, `/AcroForm /CO` calculation order (resolved field names, duplicate/unknown rejection, other entries preserved), widget appearance characteristics (`/BG`, `/BC`, `/R`, `/CA`, unrelated `/MK` keys preserved, invalid rotation/colours/indices refused atomically), and optional-content default configuration (`/OCProperties /D` `/BaseState`, `/ON`, `/OFF`, preserving `/OCGs` and other entries with unknown/duplicate/overlapping rejection). Exposed through CLI (`set/clear-field-actions`, `set/clear-form-calculation-order`, `set/clear-field-appearance`, `set-optional-content-default`) and wasm `PdfDocument`/`PdfBuilder` readers/setters, with core/CLI/wasm regressions; CLI USAGE moved to `usage.rs` to keep `main.rs` under 500 lines.
- **Wave-12 renderer conformance: direct colour spaces, device defaults, hairlines, Type 3 base encodings** (#1366): `cs`/`CS` accept direct `/DeviceGray`/`/DeviceRGB`/`/DeviceCMYK`/`/Pattern` names without resource entries and set the Table 74 initial colour (`8.6.3`, `8.6.8`); `/DefaultGray`, `/DefaultRGB`, `/DefaultCMYK` remap device spaces in content operators, images, shadings and inline images including `/Indexed` bases, `/Separation`/`/DeviceN` alternates and `/Pattern` underlying spaces (`8.6.5.6`); zero line width draws the one-device-pixel thinnest line for paths and stroked text, and text stroking follows the CTM (`8.4.3.2`, `9.3.6`); Type 3 fonts resolve named base encodings and `/BaseEncoding` character names against `/CharProcs` with `/Differences` overrides (`9.6.5`). Four generated fixtures and exact rendering assertions cover each clause.
- **Wave-12 PDF/A validation: permissions, signatures, JPEG 2000, overprint** (#1367): new clause groups `pdfa-perms` (PDF/A-2/3 `6.1.12`: `/Perms` keys and `/DocMDP` signature-reference legacy digest keys), `pdfa-signature` (`6.4.3-1`: signature `/ByteRange` must cover the whole file except the signature value), `pdfa-jpeg2000` (`6.2.8.3` PDF/A-2/3, `6.2.7.3` PDF/A-4: channel count and `colr` `METH`/`APPROX`/`CIEJab` and bit depth from JP2 boxes or J2K `SIZ`), and `pdfa-overprint` (`6.2.4.2-2`: `/OPM 1` with ICCBased CMYK fill/stroke overprinting), with eight generated clean/damaged fixtures and text/JSON CLI tests.

### Performance

- **Borrow content-stream operators and keywords in the parser** (#1369): the lexer gains allocation-free `leading()`/`take_keyword()` scans borrowing from the input slice, content-stream operator dispatch uses borrowed slices instead of an owned `Token::Keyword(Vec<u8>)` per operator, and fixed `obj`/`endobj`/`stream` keywords and integer reference lookahead no longer allocate; the existing token path remains as fallback for unusual input, preserving errors and semantics. On macOS arm64 release (`pdf2-bench --runs 7`, 3 alternating pairs, medians): `fixtures.allocations` fell **17 665 → 15 326 (-13.2%)**, `pages-1000.allocations` **44 137 → 36 131 (-18.1%)**, `stream-1mb.allocations` **163 → 149 (-8.6%)**; `fixtures.read_mb_s` **+4.2%**, `fixtures.text_pages_s` **+4.3%**, `pages-1000.pages_s` **+4.5%**, `pages-1000.text_pages_s` **+7.6%**, `pages-1000.alloc_bytes` **-0.5%**; fixture/page/stream output hashes unchanged.

All features and performance entries preserve existing output; `pdf2-bench --check` passes within tolerance and the corpus/wasm render histories record the release point.

## [1.69.2] — 2026-12-23

### Fixed

- **Resolve indirect view names in named destination arrays** (#1347): named destination lookup through outline/link `/Dest /Go` and `/OpenAction /Go` left an indirect view name unresolved, returning `DestinationKind::Unknown` while direct arrays resolved; named destination arrays now go through the explicit-array resolution path, with a failing-before regression.
- **Inherit `/MaxLen` from ancestor field dictionaries** (#1348): `/MaxLen` is inheritable (ISO 32000-2 Table 229), but `Field::max_length`, `form_field_metadata` and comb appearance generation considered only the field's own object and first widget; the walk now checks `field.ids` nearest-first before the widget fallback, restoring reads and comb regeneration.
- **Repeat alphabetic page-label letters per block of 26** (#1349): `/S /A` and `/S /a` used base-26 expansion, so page 28 read `AB` instead of `BB` (52 → `AZ` instead of `ZZ`); labels now repeat the letter for each block of 26 as specified by ISO 32000-2 12.4.2, bounded to 32 characters.
- **Clamp indexed image sample indices to `/hival`** (#1351): indexed images ignored `/hival`, so samples above it fell off the palette and painted black instead of clamping to the last entry; sample `2/255` with `hival 1` now maps to green with a regression in `image_corpus_fixes`.

### Security

- **Bound form `/V`, `/DV` and `/I` arrays before eager resolution** (#1354): direct form arrays were resolved (cloning every referenced object) before the 4096-entry cap; the shared `check_array_entries` guard now rejects oversized arrays first, with a failing-before regression.
- **Cap PDF/A UTF-8 name validation findings** (#1361): `pdfa-utf8-names` emitted one finding per invalid name without a limit; it now caps at `MAX_FINDINGS = 256` (matching `validate_value_limits`) and stops the walk at the cap, with a 300-invalid-colorant regression returning exactly 256.
- **Bound font `/Encoding /Differences` before eager resolution** (#1356): simple-font `/Differences` arrays were eagerly resolved before the 4096-entry cap; pre-check added and resolve/apply moved to `content_cmap::apply_encoding_differences`, with a regression.
- **Bound `/DeviceN` colourants to image component buffers** (#1359): renderer fixed `[f64; 4]`/`[u16; 4]` scratch buffers panicked for `/DeviceN` spaces with more than four colourants (image decode, colour-key `/Mask`, downscale, indexed lookup) and empty `/DeviceN []` panicked in `chunks_exact(0)`; component arrays are capped at 32, empty arrays rejected, and scratch sized dynamically only above four components (stack path unchanged), with six regression tests.
- **Read vertical metric arrays on demand** (#1362): `VerticalMetrics::parse` eagerly resolved entire direct `/DW2`, `/W2` and nested `/W2` run arrays before validating shape; direct arrays are now borrowed in place and entries resolved only as validated, with a regression proving trailing references are not touched.

### Performance

- **Cache objects by move on `with_object` misses** (#1352): the stream cache no longer clones on miss and delegates `get_object` through `with_object`. On macOS arm64 release, `stream-1mb` alloc bytes fell **7 355 183 → 6 306 529 (-14.26%)** with `pages_s` **+28.6%**, `pages-1000` allocations **-5.87%**, and fixture allocations **-4.58%**; fixture (`463b2347…`) and Tier-A (`dea0214b…`) output hashes identical.
- **Unroll the AES-128-CBC rounds for R6 password hashing** (#1353): 5 alternating base/candidate pairs over `crypt-r6.pdf` 1 000 opens reduced the median **1 919.6345 → 1 892.1848 ms (-1.4%)**, every pair improved; all 188 fixture pages, 27 Tier-A pages and `crypt-r6` hashes identical.
- **Paint partial-mask nearest images through row chunks** (#1357): non-group canvases use a row-wise masked painter that borrows each destination row once and keeps the same sample indices, colour-key/`/SMask` tests, coverage arithmetic and blend order. On macOS arm64 release, `colorkeymask.pdf` page 0 at scale 2.0 fell **1.5605 → 1.2890 ms (-17.4%)**, every pair improved; all 161 renderable fixture + Tier-A pages byte-identical at scales 2.0 and 1.0.
- **Scale soft-mask coverage by runs and untouched rows** (#1358): soft-mask luminosity multiplication caches repeated luminosities, scales untouched rows once from the group background, uses exact 0/255 coverage endpoints and drops the redundant `*255/255`. On macOS arm64 release, 5 alternating pairs: `soft-mask-transform.pdf` **224.762 → 155.857 ms (-30.7%, 1.442×)**, `rendering-completeness.pdf` **298.214 → 271.410 ms (-9.0%)**, `soft-mask.pdf` **289.452 → 272.692 ms (-5.8%)**; combined output hash unchanged.

All performance entries preserve output; exact hashes are recorded in the PR bodies and `pdf2-bench --check` passes within tolerance.

## [1.69.1] — 2026-12-23

### Performance

- **Scan reference tails and object-stream headers directly** (#1343): references no longer allocate a `Token::Keyword(Vec<u8>)` per reference (`Lexer::try_reference_tail`), and canonical `/ObjStm` headers are parsed without the general token parser (with fallback). On macOS arm64 release, 3 alternating pairs: fixture allocations **18 112 → 16 993 (-6.18%)**, `fixtures.pages_s` **+6.25%**; `pages-1000` allocations **59 145 → 55 142 (-6.77%)**, `pages_s` **+9.42%**, `text_pages_s` **+7.52%**; focused probes `open+catalog` **1.1763 → 0.9782 ms (-16.8%)**, `open+page0` **1.1829 → 0.9825 ms (-16.9%)**, `open+pages+pages` **2.2421 → 1.9912 ms (-11.2%)**; exact fixture and Tier-A output hashes identical.
- **Cache horizontal bilinear image samples per source row** (#1344): axis-aligned bilinear painting precomputes a bounded horizontal sample table per distinct source row (262 144 entries max) with the fallback unchanged. On macOS arm64 release, 5 alternating pairs: `tests/fixtures/images.pdf` at scale 2.0 fell **0.1540 → 0.1082 ms (-29.7%)**, every pair improved; `big-image.pdf` non-interpolated unchanged; all 147 renderable fixture + Tier-A pages byte-identical at scales 2.0 and 1.0.
- **Index predefined CMap tables once for glyph lookup** (#1350): `Predefined::by_name` builds sorted `(u16, char)` mappings (`P2CV`) and merged `[start, end)` coverage intervals (`P2VR`) once and binary-searches them instead of scanning each table from the start per glyph, removing quadratic extraction on large CMaps. On macOS arm64 release, 5 alternating pairs: extracting `90ms_rksj_h_sample.pdf` page 2 2 000 times fell **53.913 → 2.496 ms (-95.4%, 21.6×)**, every pair improved; whole fixture extraction **13.262 → 12.533 ms (-5.5%)**; all fixture + Tier-A pages and extracted text byte-identical.

All performance entries preserve output; exact fixture and Tier-A hashes are recorded in the PR bodies, `pdf2-bench --check` passes within tolerance, and the corpus/wasm render histories record the release point.

## [1.69.0] — 2026-12-23

### Added

- **Compatibility sections, initial and indexed colour spaces, inline resource colours** (#1341): renderer now honours `BX`/`EX` compatibility sections (ignoring unknown operators without reporting), treats the initial nonstroking/stroking colour spaces as DeviceGray so `sc`/`SC`/`scn`/`SCN` work before `cs`/`CS`, resolves `/Indexed` colour spaces in content and shadings with rounded real indices, and resolves inline-image `/ColorSpace` names through `/Resources /ColorSpace`; generated fixtures and exact assertions cover each clause.
- **Five PDF/A validation clause groups** (#1337): `pdfa-content-operator` (undefined content operators, including inside `BX`/`EX`), `pdfa-content-resource` (resource-referencing operators require matching Resources entries), `pdfa-utf8-names` (UTF-8 font/colourant/structure names after `#xx` expansion), `pdfa-value-limits` (integer/real ranges, string/name lengths, PDF/A-1 container capacities, indirect-object ceiling, DeviceN component counts), and `pdfa-icc-identity` (PDF/A-4 CMYK ICCBased profiles must not duplicate output-intent or blending profiles); clean and damaged fixtures plus text/JSON CLI tests cover each group.
- **Authoring parity: catalog/page `/AA` actions, portfolios `/Collection`, annotation replies, choice-field `/Opt`** (#1340): `MutableDocument` and `DocumentBuilder` now author all catalog/page additional-action triggers (modeled action serialization with atomic refusals for unmodeled actions and invalid destinations), portfolio `/View`/`/Sort`/ordered `/Schema` fields with validation, annotation `/IRT` reply threading and `/RT` relations with self/cycle refusals, and choice-field `/Opt` option lists with `/I` refresh and editable-combo literal values; all exposed through CLI commands and wasm `PdfDocument`/`PdfBuilder` bindings with regressions.

### Performance

- **Borrow page dictionaries while walking the page tree** (#1338): the page-tree walk now summarizes borrowed page dictionaries (or moves fields out of newly parsed cache-miss objects) and resolves rare indirect fields after the borrow with unchanged errors/precedence. On macOS arm64 release, `pages-1000` allocations fell **59 145 → 51 140 (-13.53%)**, alloc bytes **6 003 763 → 5 600 529 (-6.72%)**, `pages_s` **+9.25%**, and `pages-200`/`pages-100` allocations fell **-13.44%/-13.33%**; focused `open+pages` median **2.0688 → 1.9070 ms (-7.8%)**; all output hashes matched.
- **Inline non-separable blend helpers into pixel loops** (#1342): `Hue`/`Saturation`/`Color`/`Luminosity` blending and colour arithmetic now inline into the blend loops with unchanged operation order and clamping. On macOS arm64 release (5 alternating pairs), `blendmode.pdf` page 0 at scale 2.0 fell **3.4167 → 3.2230 ms (-5.7%)** and `tests/fixtures/blend-modes.pdf` page 0 fell **0.4406 → 0.3485 ms (-20.9%)**; all 143 renderable fixture + Tier-A pages were byte-identical at scales 2.0 and 1.0.

All performance entries preserve output; `pdf2-bench --check` passes within tolerance and the corpus/wasm render histories record the release point.

## [1.68.2] — 2026-12-23

### Fixed

- **Read optional-content `/Configs` beside `/D`** (#1320): `/OCProperties` places `/Configs` next to `/D` (ISO 32000 Table 99), but the reader looked inside `/D`, ignoring named configurations in `/D /AS` and leaving default layer visibility wrong; the reader now checks `/OCProperties` first with the missing-name fallback and existing/new optional-content regressions.
- **Advance over unmapped simple-font codes in positioned text** (#1321): `search_matches` dropped unmapped simple-font codes (e.g. WinAnsi 0x81) instead of advancing by their `/Widths`/`/MissingWidth`, so match boxes disagreed with `spans` (text at 105 instead of 107.5 after a leading unmapped code). Zero-character pieces now carry advances (or a new `Line::leading`), included in `bounds_of` and run-origin kerning; two text-spacing regressions cover it.
- **Check `ToggleNoView` instead of `ReadOnly` in PDF/A annotation flags** (#1323): the PDF/A-2/3/4 annotation flag mask used bit 7 (ReadOnly, 64) instead of bit 9 (ToggleNoView, 256), falsely flagging compliant ReadOnly annotations and missing forbidden ToggleNoView annotations; the mask and a failing-before/passing-after CLI regression are updated.
- **Ignore XMP comments when reading metadata fields** (#1324): commented-out `<dc:title>` or `<rdf:Description>` tags were parsed as live metadata; the shared markup scanner now skips comments, CDATA, processing instructions and declarations in both element and attribute readers, with a metadata-comments regression.

### Security

- **Bound `/ObjStm` entry bodies to disjoint offsets** (#1329): `/ObjStm` entries sharing a body offset can no longer multiply parsed/decoded bytes beyond the decode budget and object ceiling; aliased offsets are refused and each object's slice is bounded by the next sorted offset. Regression covers aliased and out-of-order distinct offsets.
- **Cap wasm annotation border-dash arrays before allocation** (#1330): `setAnnotationBorderStyle` passed a JS array length straight to `Vec::with_capacity`, so `new Array(2**32 - 1)` trapped the wasm instance before the library's 4096-dash cap; it now uses the shared `array_len` guard before allocation and iteration, with a Node `check-wave10` regression.
- **Bound and index dictionary entries** (#1331): one dictionary is capped at 65,536 entries and keys past 128 entries are indexed with a `BTreeMap` to remove the O(N²) parse path while preserving insertion order and duplicate replacement; parse-end-to-end and duplicate-replacement regressions cover the cap/index.
- **Share the ICCBased profile decode budget across PDF/A validation** (#1332): the PDF/A ICCBased walk decoded every reached profile under only the per-stream 256 MiB limit; profiles now charge one shared budget seeded from `document.decoded_limit()`, restore the limit after the walk and treat failed decode as budget exhaustion; a ten-profile unit test pins the behavior.

### Performance

- **Row-chunk full-mask nearest images** (#1326): full-mask nearest image painting now walks destination rows in chunks instead of per-pixel indexing. On Apple M3 (macOS arm64, release, `blendmode.pdf` page 1 at scale 2.0, 5 alternating pairs), render fell **3.993 → 3.773 ms (-5.5%)**, every pair improved; all fixture and Tier-A pages were byte-identical at scales 2.0 and 1.0 (`bd95d914…`, `546796e9…`), and budgets 1160/1300 KiB held.
- **Cache parsed fonts on the document across pages** (#1327): per-page font resources rebuilt `/ToUnicode` CMaps every extraction; an `Arc<Font>` cache keyed by indirect font dictionary id (bounded to 16 entries, cleared by `set_decoded_limit`) preserves `Document: Send` and Debug size while reusing parsed fonts. On Apple M3 (macOS arm64, release, 3 alternating pairs, 800 extraction passes), `ArabicCIDTrueType.pdf` fell **0.0611 → 0.0097 ms (-84.1%, 6.30×)**, `arial_unicode_ab_cidfont.pdf` **0.0094 → 0.0039 ms (-58.5%)**, and whole Tier-A read+text **14.0414 → 13.0299 ms (-7.2%)**; identical output hashes and `pages-1000` allocations fell **67 141 → 59 143 (-11.9%)**, bytes **7.61 → 5.96 MB (-21.7%)**, with wasm gzip under budgets.
- **Tabulate soft-mask transfer functions once** (#1333): soft-mask transfer-function evaluation tabulates each function once per draw instead of per pixel while preserving the same arithmetic and output. On Apple M3 (macOS arm64, release, `rendering-completeness.pdf` 8 pages at scale 2.0, 5 alternating pairs), render fell **3.749 → 2.162 ms (-42.3%)**, every pair improved; exact page hashes matched at scales 2.0 and 1.0 (`bbd8689e…`, `fba31466…`), and gzip budgets held.

All performance entries preserve output; `pdf2-bench --check` passes within tolerance and the corpus/wasm render histories record the release point.

## [1.68.1] — 2026-12-22

### Performance

- **Append printable ASCII runs in simple-font decoding** (#1317): `Encoding` records whether printable ASCII `0x20..=0x7E` maps to itself, and `Font::decode_into` appends a contiguous run with one validated `push_str` and one width loop while counting codes/spaces/advances identically; non-printable, unmapped, high bytes and `/Differences` keep the per-code path. On Apple M3 (macOS 26.6.2 arm64, release, 1 MB content PDF, median of 50 passes per invocation, 3 alternating pairs), extraction fell **5.2360 → 3.6091 ms (-31.1%)**; `pdf2-bench` `stream-1mb.read_mb_s` rose **593.2 → 913.9** and `text_pages_s` **593.5 → 877.7**, with all 42 metrics within tolerance. Exact content/text/span hashes matched (`562f31ee…` fixtures, `7e415e8e…` tier-a, `5a05b128…` stream1mb), with unchanged wasm budgets.
- **Sum periodic 4:3 image-downscale runs in fixed groups** (#1319): the downscale path detects repeating 1,2,1-pixel 4:3 runs and sums each 12-byte group into three target cells. On Apple M3 (macOS arm64, release, `big-image.pdf` page 1 at scale 2.0 with fresh image cache, 3 alternating pairs), render fell **882.9 → 716.2 ms (-18.9%, 1.233×)**, every candidate below its paired base; all 149 fixture pages at scale 2.0 matched FNV-1a `11801335…` and budgets held.
- **Specialize axis-aligned shading function rows** (#1322): function-based shadings now split axis-aligned and general loops, store the contiguous in-domain column range for linear inverses and zip pixel chunks against it, and force-inline the compiled calculator `execute` loop into the direct shading path while preserving evaluation order and domain checks. On Apple M3 (macOS arm64, release, all render codec features, `function_based_shading.pdf` page 1 at scale 2.0, 5 alternating pairs), render fell **10.773 → 10.151 ms (-5.8%)**, every pair improved; all fixture and Tier-A pages were byte-identical at scales 2.0 and 1.0 (`bd95d914…`, `546796e9…`) and budgets held.

All performance entries preserve output; `pdf2-bench --check` passes within tolerance and the corpus/wasm render histories record the release point.

## [1.68.0] — 2026-12-22

### Features

- **Authoring/document-model wave 10** (#1312): four additive user-visible features across core, wasm and CLI — viewer page-boundary preferences (`/ViewArea`, `/ViewClip`, `/PrintArea`, `/PrintClip`, §12.2 Table 150) with validated setters and Table 150 defaults; annotation visual property authoring (`/BM`, `/IC`, `/BS`, §12.5.2 Table 164, §12.5.3 Table 166, §11.3.4) with read helpers, validated setters, CLI flags and wasm bindings; annotation identity/timestamp authoring (`/M`, `/NM`, §12.5.2/§7.9.4) with date/text caps; and page identity parity (`/LastModified`, `/UserUnit`, §7.7.3.3/§7.7.3.4) across builder, mutable document, wasm and CLI. Atomic refusal and round-trip tests cover every addition.
- **PDF/A validation wave 10** (#1315): five new bounded, clean/damaged-fixture-tested profile clause groups — `pdfa-icc-based` (ICC profile stream rules, §6.2.3.2/§6.2.4.2), `pdfa-separation` (§6.2.4.4), `pdfa-font-encoding` (§6.3.7/§6.2.11.6/§6.2.10.6), `pdfa-composite-font` (Type 0 descendant font rules, §6.3.3.1–3/§6.2.11.3.1–3/§6.2.10.3.1–3) and `pdfa-inline-image` (§6.1.10/§6.1.9), with generated clean/damaged pairs, text/JSON CLI tests and a zero-structural-finding corpus control.
- **Rendering/PDF 2.0 wave 10** (#1316): five rendering additions with generated fixtures and exact tests — `/Lab` image conversion with default/explicit `/Decode` (§8.6.5.5/§8.9.5.2 Table 90); negative tiling-pattern `/XStep`/`/YStep` lattice handling (§8.7.3 Table 73); odd dash arrays repeated to pair length (§8.4.3.6); vertical writing `/W2`/`/DW2` advances with compact hostile-range parsing (§9.7.4.3); and composite-font word spacing applying `Tw` only to single-byte code 32 (§9.4.4/§9.3.3). Existing fixture pixels are unchanged.

### Performance

- **Inflate small Flate streams directly into a bounded Vec** (#1314): small content and `/ToUnicode` streams below the 16 KiB `fdeflate` threshold now decode through a non-wrapping bounded `Vec` and stack `DecompressorOxide` instead of allocating a full streaming `InflateState` and copying from a 32 KiB stack chunk, preserving `Limit`/malformed error mappings and the `no_std` streaming implementation. On Apple M3 (macOS arm64, release, 3 alternating pairs), `ArabicCIDTrueType.pdf` (12 000 page extractions) fell **695.2 → 660.9 ms (-4.9%)**, every candidate run below every baseline run; Tier-A read+text (26 PDFs, 500 passes) fell **479.3 → 466.8 ms (-2.6%)**. Extracted-text hashes were identical over all 149 fixture pages (`e7c9bf1e…`) and 27 Tier-A pages (`0c9ade08…`), with wasm gzip inside the combined budgets.

All performance entries preserve output; `pdf2-bench --check` passes within tolerance and the corpus/wasm render histories record the release point. The release gate verifies `cargo gate --full`, release PR CI, `main` CI/Pages, and the five published artefacts.

## [1.67.2] — 2026-12-22

### Fixed

- **Resolve indirect `/BaseEncoding` in extraction and rendering** (#1299): a font with `/BaseEncoding 8 0 R` resolving to `/WinAnsiEncoding` was ignored and fell back to `StandardEncoding`; byte `0xE9` extracted as empty and traced glyph text was wrong. Both text extraction and the renderer now resolve the base encoding through the document, with the borrowed fast path declining non-direct bases; regression tests cover both lookup paths.
- **First recognized annotation `/BM` array mode** (#1301): annotation `/BM [/Bogus /Multiply]` inspected only the first array item, reported `BM` and fell back to Normal; the annotation painter now scans for the first recognized blend mode (matching the ExtGState path), pinned by generated `annotation-bm-array.pdf` exact-pixel test.
- **Zero-width or zero-height annotation `/Rect` is zero area** (#1303): the PDF/A appearance check exempted a missing `/AP` only when both rectangle dimensions were zero, false-flagging zero-width or zero-height annotations with `pdfa-appearance (6.3.3)`; `zero_area_rect` now accepts either zero dimension, with a PDF/A-2b regression.

### Security

- **Cap qualified form field names** (#1309): `/AcroForm /Fields` now applies the text-size cap to the joined ancestor `/T` qualified name, so nested fields cannot multiply ancestor limits through a shared subtree; regression test covers the joined-name limit.
- **Bound object-number arithmetic in `MutableDocument`** (#1310): `/Size` is parsed with `u32::try_from`, an exhausted object-number state and fallible `try_add_object` return `Error::TooMany` across authoring helpers, and xref/trailer `/Size` arithmetic is checked; regression tests cover exhaustion and atomic refusals.
- **Bound PDF/A Type 0 `/DescendantFonts` recursion** (#1311): a crafted `/DescendantFonts` self-cycle or 4→5→4 cycle stack-overflowed (`SIGABRT`) `check --profile pdfa-2b`; indirect descendant font ids now share the walker's visited set and `MAX_RESOURCE_DEPTH` bound. Regression tests cover both cycles.

### Performance

- **Build classic cross-reference maps in bulk** (#1302): classic xref rows are collected in a reserved `Vec` and inserted into the `BTreeMap` in bulk with stable sort/dedup preserving first-wins duplicates. On Apple M3 (macOS 26.6.2 arm64, release, 3 alternating pairs), the `objects65000` probe fell **3.6200 → 1.2535 ms (-65.4%, 2.89×)**; `pdf2-bench` `objects-65000.read_mb_s` rose **1 057.2 → 2 894.1 (+173.8%)**, `allocations` fell **10 907 → 5 989 (-45.1%)**, and `alloc_bytes` rose deliberately to 8 304 183 from the transient bulk buffer (baseline updated). All fixture/tier-a/objects65000/pages1000/stream1mb output hashes were identical; WASI smoke budget stepped to 284 KiB with a dated note (browser 268 KiB, package budgets 1140/1276 KiB preserved).
- **Scan contiguous CMap hex tokens directly** (#1306): CMap parsing scans contiguous hex tokens and decodes `TightUnits` directly without UTF-8 revalidation on insert. On Apple M3 (release, 3 alternating pairs), `cidfont_cmap_overflow.pdf` extraction (2 000 extractions) fell **900.4 → 812.1 ms (-9.8%)** and whole Tier-A read+text (500 passes) **518.4 → 494.9 ms (-4.5%)**, with identical fixture/Tier-A hashes (`bfab3405…`, `0c9ade08…`) and budgets held.
- **Scan recovery objects once without stream payloads** (#1308): internal `Parser::without_stream_payloads` validates stream extents without copying payloads, and recovery reads each in-use object once while finding `/ObjStm`, catalog and `/XRef` trailer root together. On Apple M3 (release, 3 alternating pairs, all 472 corpus/tier-a PDFs), recovery fell **16.5321 → 14.5878 ms (-11.7%)** with identical fixture/Tier-A hashes (`7e415e8e…`, `7670c603…`) and unchanged budgets.

All performance entries preserve output; `pdf2-bench --check` passes within tolerance and the corpus/wasm render histories record the release point.

## [1.67.1] — 2026-12-22

### Performance

- **Slice-walk soft-mask coverage rows** (#1300): `ClipMask::multiply_mapped` now walks each row as a coverage slice zipped with the group canvas RGBA chunks instead of per-pixel `Canvas::pixel` and coverage indexing, covering `/S /Luminosity`, mapped luminosity with `/TR` and `/S /Alpha` with unchanged `u16` arithmetic. On Apple M3 (macOS arm64, release, `soft-mask.pdf` page 1 at scale 2.0, 500 renders per process, 5 alternating pairs), render fell **0.5830 → 0.4843 ms (-16.9%)**, every pair improved; all 174 fixture and Tier-A pages were byte-identical at scales 2.0 and 1.0 (`83c67b2e…`, `a50c338c…`), and gzip budgets held.
- **Share parsed fonts across `Tf` and `q`/`Q`** (#1304): `TextInterpreter` stores fonts behind `Rc` and `widths_of` reuses the resolved descendant CIDFont dictionary instead of cloning font data per `Tf`. On Apple M3 (macOS arm64, release, 3 alternating pairs), `ArabicCIDTrueType.pdf` extraction (12 000 extractions) fell **842.92 → 721.52 ms (-14.4%)**, `90ms_rksj_h_sample.pdf` fell **339.94 → 332.38 ms (-2.2%)**, and whole Tier-A read+text (80 passes) fell **107.1 → 95.3 ms (-11.1%)**; fixture and Tier-A extracted-text hashes were identical (`bfab3405…`, `0c9ade08…`), with unchanged wasm budgets.
- **Row-wise solid rectangle interior blends** (#1305): full-coverage, full-mask, non-group rectangle interiors now use `Canvas::blend_opaque_run`/row-wise `blend_run` for Normal translucent, separable and non-separable modes, keeping fractional edge columns on the per-pixel path and preserving arithmetic/order. On Apple M3 (macOS arm64, release, `blend-modes.pdf` page 0 at scale 2.0, 500 renders per process, 5 alternating pairs), render fell **0.7107 → 0.4425 ms (-37.7%)**, every pair improved; `alpha.pdf` at scale 2.0 (3 pairs) fell **0.0696 → 0.0495 ms (-28.9%)**. All 174 fixture and Tier-A pages were byte-identical at scales 2.0 and 1.0 (`83c67b2e…`, `a50c338c…`), and gzip budgets held.

All performance entries preserve output; `pdf2-bench --check` passes within tolerance and the corpus/wasm render histories record the release point.

## [1.67.0] — 2026-12-22

### Features

- **Authoring/document-model wave 9** (#1289): five user-visible additions across core, wasm and CLI — form field metadata authoring (`/TU`, `/TM`, `/RV`, `/DS`, §12.7.3); page transition effect authoring (`/Dm`, `/M`, `/Di`, §12.4.4 Table 164); page transparency group `/Group` read/write (§11.4 Table 57); catalog/page `/AA` additional-actions read model (§12.6.3); and catalog `/Collection` portfolio read model (§12.3.5). Atomic refusal and round-trip tests cover the new fields, including wasm authoring parity and semver-clean public additions.
- **PDF/A validation wave 9** (#1290): five new bounded, clean/damaged-fixture-tested profile clause groups — `pdfa-prohibited` (catalog prohibited keys/alternate presentations/requirements, PDF/A-2/3/4 §6.10–§6.12), `pdfa-rendering-intent` (content `ri`, image `/Intent`, ExtGState `/RI` domains, §6.2.9/§6.2.6), `pdfa-xmp-encoding` (UTF-8 XMP packet enforcement, §6.6.2.1/§6.7.2.1), `pdfa-embedded-compliance` (embedded PDF/A identification checked under a capped decode budget, §6.8/§6.9), and `pdfa-limits` (content `q`/`Q` nesting and page boundary §6.1.12/§6.1.13). Text/JSON CLI tests and the strict corpus control pass.
- **Rendering/PDF 2.0 wave 9** (#1292): four rendering additions with generated fixtures and exact-pixel tests — resampling independent-resolution image soft masks (`/SMask`, Table 143); `/ExtGState /BM` array uses the first recognized blend mode (§11.6.3); radial shading `/Domain` mapping and the zero-radius rule (Table 80); and annotation `/AS` naming an undefined appearance state now draws nothing (§12.5.5). The duplicate `/LJ 2` bevel fix already shipped in 1.66.2 is preserved from main, existing fixture pixels are unchanged, and the fixture allocation baseline reflects the new fixtures.

### Performance

- **Build `/ToUnicode` mappings in a sorted vector** (#1293): CMap parsing collects mappings into a sorted `Vec` with last-wins deduplication and binary-search lookup instead of per-entry `BTreeMap::insert`, while preserving the 16 MiB mapped-text cap and all mapping/error semantics. On Apple M3 (macOS 26.6.2 arm64, release, 342 Tier-A PDFs opened once and `extract_text` on every page, 5 runs per invocation, 3 alternating pairs), extraction fell **3.591 → 2.556 ms (-28.8%)**; all corpus fixture text hashes were identical (corpus FNV `df290d61…`, fixtures `b611834f…`), spans matched (`cbf29ce4…`), and wasm gzip stayed within the combined budgets.

### Tests

Every feature group carries its own generated fixtures and exact/contract tests; the release gate runs `cargo gate --full`, the release PR CI and `main` CI/Pages deploy, and the published artefacts are verified from crates.io, npm, GitHub releases, docs.rs and the live Pages `build.json` by `scripts/release.sh`. All performance entries preserve rendered output; `pdf2-bench --check` passes within tolerance and the corpus/wasm render histories record the release point.

## [1.66.2] — 2026-12-22

### Fixed

- **Choice field options inherited from ancestor fields** (#1275): `Field::choices` and the choice-fill reader now resolve `/Opt` nearest-first through the field's ancestor chain (with bounded reference resolution and null fallthrough) instead of inspecting only the leaf dictionary, so hierarchical choice fields return their inherited options and `set_choice` succeeds; a regression test failed before the fix.
- **Malformed annotation `/M` dates no longer fail the page** (#1276): `page_annotation_dates` and `page_annotation_details` now read an invalid annotation `/M` date as absent while all valid annotations remain readable; a regression test failed before the fix.
- **`/ExtGState /LJ 2` maps to bevel** (#1278): the `LJ` graphics-state entry now maps value 2 to `Join::Bevel`, matching the `j` operator's Table 57 mapping and Table 58; the bevel-corner pixel regression test failed before the fix.
- **Revision 6 passwords truncated to 127 bytes** (#1281): encryption revision 6 user/owner passwords are truncated to the ISO 32000-2 §7.6.4.3.3 limit on both read and write, so a 127-byte prefix opens and saves the same document; a regression test failed with `wrong password for an encrypted document` before the fix.

### Security

- **Bound destination resolution chains against cycles** (#1279): recursive indirect-reference, string-name alias and named-destination walks in `navigate::resolve_destination` now enforce `MAX_DESTINATION_DEPTH = 32` and return `Error::Malformed` on cycles; crafted `<< /A (A) >>` or two-reference cycles previously overflowed the stack (`SIGABRT`). Regression tests cover both crafted cycles.
- **Cap total mapped text of a `/ToUnicode` CMap** (#1282): `bfchar`/`bfrange` mappings now charge mapped text bytes against a cumulative 16 MiB budget (`MAX_MAPPING_TEXT_BYTES`), with a scalar lower-bound pre-check before expanding ranges; a ~2 KiB destination over `<0000>..<FFFF>` previously expanded to 32 MiB and a 1 Mi-code range could exceed 1 GiB from a few KiB. Refused with `Error::TooMany`.
- **Bound CLI authoring JSON reads before loading** (#1284): `authoring_json::read` and `set-outlines` now use `json_parse::read_bounded` (`File::take(MAX_INPUT_BYTES + 1)`) so oversized files and endless streams/FIFOs are refused before the 16 MiB JSON parser cap; oversized-file and Unix-FIFO regression tests failed before the fix.
- **Cap authored page content streams at 4096** (#1287): `append_page_content` and `prepend_page_content` now refuse to grow `/Contents` past the reader's 4096-stream limit with `Error::TooMany` before inserting objects, so authored documents stay readable; a regression test failed before the fix.

### Performance

- **Pre-rotated AES T-tables for R6 password hashing** (#1286): revision-6 AES-128-CBC password hashing now uses pre-rotated `TABLE1`/`TABLE2`/`TABLE3` alongside `TABLE0`, avoiding per-round rotates. On Apple M3 (macOS-aarch64, release, alternating pairs, median of 50 in-process runs), `crypt-r6.pdf` `Document::open_with_password` fell **2.056 → 1.845 ms (-10.3%, 7 pairs)** and `encrypted-r6.pdf` **2.079 → 1.900 ms (-8.6%, 5 pairs)**; page contents and extracted text hashes were identical and wasm budgets held.
- **Fast-path uniform RGB downscale rows** (#1291): uniform 1/2/3-channel RGB downscale chunks use a dedicated row-summing fast path while non-uniform paths stay unchanged. On Apple M3 (macOS-aarch64, release, `big-image.pdf` at scale 2.0, 300 renders per process, 5 alternating pairs), render fell **2.3990 → 1.9140 ms (-20.2%)**, every pair improved; scale 2.5 was neutral. All 156 fixture and Tier-A pages were byte-identical at scales 2.0 and 1.0 (`6990a291…`, `75a8c461…`), and gzip budgets held (npm 1,131,977 / demo 1,275,402 within 1120/1272 KiB).
- **Blend translucent axial shading rows at once** (#1294): horizontal axial shadings in Normal mode at alpha below 1 route full-coverage runs through `Canvas::blend_normal_run` while partial coverage, non-Normal modes and group canvases keep the per-pixel path. On Apple M3 (macOS-aarch64, release, `alphatrans.pdf` page 1 at scale 2.0, 250 renders per process, 3 alternating pairs), render fell **3.6724 → 3.0270 ms (-17.6%)**, every pair improved. All 156 fixture and Tier-A pages were byte-identical at scales 2.0 and 1.0 (`6990a291…`, `75a8c461…`), and gzip budgets held (npm 1,132,552 / demo 1,276,392 within 1120/1272 KiB).

All performance entries preserve output; `pdf2-bench --check` passes within tolerance and the corpus/wasm render histories record the release point.

## [1.66.1] — 2026-12-22

### Performance

- **Fold calculator shading constants and specialize pair outputs** (#1283): `/FunctionType 4` programs fuse a right-hand constant into immediate instructions (`AddConst`/`MulConst`/…), fold unary constant operations and specialize the two-input shading output count at compile time while preserving arithmetic order, error cases and interpreter fallback. On Apple M3 (macOS arm64, release, `function_based_shading.pdf` page 1 at scale 1.0, alternating 7 pairs, each median of 50 in-process renders), render fell **3.017 → 2.807 ms (-7.0%, 1.075×)**. All 26 Tier-A and committed fixture page hashes were identical (`6df8eb3c…` on the target page), with unchanged wasm budgets.
- **Table translucent normal fills** (#1280): full-mask Normal-mode coverage rows at alpha below 1 use a cached 256-entry LUT built with the exact `blend_normal_untouched` arithmetic, while partial edge pixels and other paths stay unchanged. On Apple M3 (macOS arm64, release, `alphatrans.pdf` page 1 at scale 2.0, 300 renders per process, 5 alternating pairs), render fell **3.9460 → 3.5679 ms (-9.6%)**; 156 fixture and Tier-A pages at scale 2.0 and scale 1.0 had identical pixel SHA-256 (`6990a291…`, `75a8c461…`). Wasm budgets stepped to 1120/1272 KiB with the dated CI measurement note (npm 1,140,193 measured; local 1,132,298/1,273,721 within).
- **Hoist mesh direct-colour samples** (#1285): mesh shading resolves each triangle's direct Gray/RGB/CMYK component samples once before row/pixel loops and inlines per-pixel byte evaluation, preserving barycentric/component arithmetic and function/other colour-space paths. On Apple M3 (macOS 26.6.2 arm64, release, `mesh-shading.pdf` 5 pages, 7 runs × 5 inner renders): scale 4 **10.825 → 9.221 ms (-14.8%, 5 pairs)** and scale 2 **2.778 → 2.386 ms (-14.1%, 3 pairs)**; wasm scale 4 (Node, 3 alternating pairs) **22.30 → 20.36 ms (-8.7%)**. All 129 fixture pages and 226 Tier-A pages were byte-identical (mesh scale-4 SHA-256 `75e17b5a…`); gzip budgets unchanged (npm 1,131,823, demo 1,274,135).

All performance entries preserve rendered output; `pdf2-bench --check` passes within tolerance and the corpus/wasm render histories record the release point.

## [1.66.0] — 2026-12-22

### Features

- **Authoring completeness** (#1270): five user-visible document capabilities across the core API, wasm and CLI — viewer print preferences (`/PrintPageRange`, `/NumCopies`, `/Enforce`) exposed through additive `ViewerPrintPreferences` and builder/mutable setters; full `MarkInfo` (`/Marked`, `/Suspects`, `/UserProperties`) read/write/clear; page-level XMP `/Metadata` streams with a 1 MiB cap and encrypted round-trip; structured `/PageLabels` number-tree ranges (`Document::page_label_ranges`, wasm `pageLabelRanges`, CLI `page-label-ranges`); and wasm authoring parity for metadata fields, flatten-all-annotations, page-piece cleanup and developer-extension/output-intent editing.
- **PDF/A validation clause groups** (#1272): five new bounded, clean/damaged-fixture-tested profile checks — device colour-space use (`rg`/`RG`/`k`/`K`, Default colour spaces, output-intent ICC and PDF/A-4 blending spaces), halftone names/transfer functions, font dictionary/`FontFile3`/Type 0 descendant checks, PDF/A-3 embedded-file `/AF` association, and optional-content `/Order` coverage — with text/JSON CLI tests and a zero-finding control run over the corpus.
- **Rendering and PDF 2.0 completeness** (#1273): five rendering additions with exact-pixel fixtures — optional-content `/OCMD /VE` visibility expressions and single-group `/OCGs`; image soft-mask `/Matte` unblending before colour conversion; soft-mask group `/Matrix` and `/BBox`; isolated Form XObject transparency groups; and blend modes over a transparent group backdrop. Existing fixture pixels are unchanged.

### Performance

- **Full-mask normal coverage row painting** (#1271): `fill_polygons_with` hoists the common full-mask Normal-mode coverage row into `Canvas::paint_coverage_normal`, avoiding per-pixel mode/alpha/mask checks and using direct opaque writes for fully covered pixels; `blend_normal_untouched` is force-inlined natively only. On Apple M3 (macOS 26.6.2 arm64, release, alternating baseline/candidate, 7 runs × 30 inner renders), `tests/fixtures/book.pdf` at scale 4 fell **5.287 → 4.955 ms (-6.3%, 5 pairs)** and `paths.pdf` at scale 4 **0.532 → 0.424 ms (-20%, 3 pairs)**; all 114 pages over 72 committed fixtures and all 226 pages over 342 Tier-A corpus files were byte-identical (concatenated SHA-256 `c560b0ee…` and `58f98cbe…`), wasm pixels matched, and gzip budgets held.
- **Allocation-free ToUnicode CMap parity** (#1274): `/ToUnicode` CMap parsing borrows hex digits/keywords from the input stream, decodes hex through a borrowing iterator and stores mapped text up to 15 UTF-8 bytes inline instead of allocating `Vec`/`String` per token, while preserving mapping bounds, errors, bfrange carry and overwrite semantics. On Apple M3 (macOS arm64, release, alternating 5 pairs, each median of 30 in-process repetitions), `cidfont_cmap_overflow.pdf` text extraction fell **1.685 → 0.895 ms (-46.9%, 1.88×)**; per-file text SHA-256 matched for all 26 Tier-A corpus files and wasm gzip stayed under budget (npm 1,101,939 / demo 1,245,116).

### Tests

Every feature group carries its own generated fixture and exact/contract tests; the release gate runs `cargo gate --full`, the release PR CI and `main` CI/Pages deploy, and the published artefacts are verified from crates.io, npm, GitHub releases, docs.rs and the live Pages `build.json` by `scripts/release.sh`. All performance entries preserve rendered output; `pdf2-bench --check` passes within tolerance and the corpus/wasm render histories record the release point.

## [1.65.2] — 2026-12-22

### Correctness

- **PDF/A-1b Info/XMP dates compared by UTC instant** (#1264): `validate_info::dates_equivalent` now compares instants whenever both date strings carry timezone offsets instead of comparing local fields first, so equal instants in different zones no longer produce a false `pdfa-info-sync (6.7.3)` finding; regression cases cover equal and differing instants.
- **Authored FreeText appearance lines on bare CR** (#1265): `wrap_lines` splits authored multiline FreeText values on `\r`, `\n` and `\r\n`, so bare-CR lines render as separate lines instead of an escaped carriage return; regression tests cover all three terminators.
- **CID `/W` range widths and indirect width entries** (#1267): extraction now applies a `/W` range width (`c_first c_last w`) to every CID in the range instead of only the first, and extraction plus renderer resolve indirect `/DW`, `/W` entry arrays and nested width numbers through the document; regression tests cover range widths and indirect widths in text extraction and vertical rendering.

### Security

- **Output-intent ICC profile cap** (#1259): authored `/OutputIntents` ICC profiles are capped at 16 MiB in `validate_output_intents` (covering `DocumentBuilder` and `MutableDocument`), checked before the wasm `Uint8Array` copy, and read through `take(MAX+1)` in the CLI; refusal tests cover library, wasm and CLI paths.
- **Traced glyph output cap** (#1262): `render_page_traced` caps painted glyphs at 65,536 per page (`Error::TooMany { what: "traced glyphs" }`) across Type 3, simple and CID paths and checks annotation appearance glyphs before merging, preventing unbounded `glyphs()`/`glyph_texts()` output for crafted text runs; untraced raster rendering is unaffected.
- **Public fax decoder parameter bounds** (#1261): `pdf2::fax::decode` now validates `/Columns` and `/Rows` (100,000 limit) before stride and buffer allocation, so direct callers cannot trigger gigabyte allocations with crafted `Params`; crafted billion-column/row refusal regression added.

### Performance

- **Force-inline raster scan helpers on native** (#1260): `spans_into`, `push_row_crossings`, `spans_row_into` and `accumulate_span` use `#[inline(always)]` on non-wasm targets only (plain `#[inline]` on wasm32, where unconditional force-inlining measured 4.5% slower). Native `book.pdf` fell 2.49 → 2.10 ms/page (~16%, 5 alternating pairs); wasm stayed neutral, 145-page output hash was identical, and gzip budgets held.
- **Axis-aligned colour-key masked images row-wise** (#1263): `Image::paint_axis_aligned_nearest` now handles `/Mask` colour-key images by reusing the per-column/row sample and mask indices already computed for `/SMask`, with the same coverage/blend arithmetic. `colorkeymask.pdf` page 0 fell 0.5598 → 0.4539 ms (~18.9%, 5 alternating pairs); 145 wasm page hashes and native 146-page hash stayed identical, with +23 B npm gzip.
- **Reuse cached small image dictionaries across draws** (#1266): the renderer's small-image cache stores the stream dictionary alongside the decoded image, so repeated image draws recheck optional-content visibility and paint without re-resolving/cloning the encoded image stream; direct `/XObject` dictionaries are borrowed instead of cloned. `blendmode.pdf` fell 1.6172 → 1.5956 ms (~1.3%, 4 alternating pairs) with 141 page hashes identical and budgets unchanged.

## [1.65.1] — 2026-12-22

### Performance

- **Tabulate 8-bit full-image colour conversion** (#1251): full-image 8-bit `/Decode` mappings are tabulated once per component and Device Gray/RGB/CMYK/simple Indexed conversion runs through byte/f64 table lookups with identical arithmetic; masked, downscaled, indexed, tint, ICC and 16-bit paths unchanged. `colorkeymask.pdf` page 0 render fell 0.9606 → 0.5660 ms (~41% faster, 3/3 alternating pairs), with identical pixel hashes across 129 fixture and Tier-A pages and unchanged wasm budgets.
- **Reduce text-interpreter allocations** (#1255): the per-page font cache changed from `BTreeMap` to a small `Vec` and `/Tf` moves its operand name into the key instead of cloning it. Native `pages-1000` allocations fell 60,141 → 59,141 (-1.66%) and allocated bytes 7,429,515 → 6,403,515 (-13.81%), with identical pixel+text hashes over 146 fixture and Tier-A pages; wall-clock stayed within host noise.
- **Write downscaled image rows into slices** (#1256): the streaming downscale path preallocates the target grid and writes emitted rows into slices, adding a single-LUT fast path for uniform integer downscales while preserving arithmetic and row order. `big-image.pdf` streaming downscale was ~5.5% faster natively (6 alternating pairs) and ~2.0% faster in wasm (21 alternating samples), with an identical 145-page render hash and gzip within budget.

## [1.65.0] — 2026-12-22

### Features

- **Author catalog extensions, output intents, associated files and page presentation** (#1247): `DocumentBuilder`, `MutableDocument`, wasm `PdfBuilder` and the CLI now write developer extensions (`/Extensions`), output intents (`/OutputIntents` with embedded `/DestOutputProfile` and `/N`), catalog associated files (`/AF` via document attachment relationships), and page presentation (`/Trans`, `/Dur`, `/Tabs`). Each addition has atomic validation/refusal tests, encrypted builder round-trip coverage, CLI and Node checks, and updated feature/spec documentation.
- **PDF/A-4 catalog, XMP, CIDFont and PDF/A-1 Info clauses** (#1250): validation now checks PDF/A-4 catalog `/Perms` (only `/UR3`/`/DocMDP`), rejects `/DestOutputProfileRef`, requires the XMP PDF/A Identification namespace URI, validates embedded Type 2 CIDFont `/CIDToGIDMap`, and restricts PDF/A-1b `/Info` to standard keys. Includes four generated damaged fixtures plus text/JSON CLI tests and a refreshed fixture benchmark baseline.
- **Rendering and PDF 2.0 completeness** (#1252): soft masks honour `/BC` backdrop colour and `/TR` transfer functions; shadings clip to `/BBox` and shading patterns paint `/Background`; `/ExtGState /Font` selects font and size with `q`/`Q` state; sampled `/Function` doors support 1/2/4/8/12/16/24/32-bit `/BitsPerSample` while refusing invalid widths. Covered by generated fixture `rendering-completeness.pdf` and seven exact-pixel/equivalence tests.

### Performance

- **Masked nearest image blending** (#1249): `paint_axis_aligned_nearest` borrows the destination row once for full-mask non-Normal `/SMask` image draws and shares an opaque non-group blend helper, preserving arithmetic and order. `blendmode.pdf` render fell 1.7064 → 1.6187 ms (-5.1%, 3/3 alternating pairs); all 129 fixture and Tier-A page pixel hashes stayed identical, with unchanged wasm budgets.

## [1.64.5] — 2026-12-22

### Correctness

- **Legacy `/Border` annotation dashes** (#1239): `Document::page_annotation_details` now reads the positional `/Border [x y width [dashes...]]` array and exposes `border_dashes`, sharing the bounded dash parser with `/BS /D` while preserving `/BS` precedence.
- **PDF/A-4 catalog `/Version`** (#1241): `check --profile pdfa-4` validates catalog `/Version` as name objects per ISO 19005-4 §6.1.12-1, reporting `pdfa4-catalog-version` for `/Version /1.7`, `/2.x`, invalid strings and wrong object types while accepting `/Version /2.0` and `/2.1`.
- **Identity-V and UTF-8 BOM strings** (#1242): the renderer recognises `/Identity-V` as vertical identity CMap, rejects other Identity-prefixed names, and `pdfdoc_decode` handles PDF 2.0 UTF-8 BOM strings per ISO 32000-2 §7.9.2.2 before falling back to PDFDocEncoding.

### Security

- **PDF/A validator annotation walks** (#1222): the validator now bounds annotation inspection with seen-object tracking and a work budget, preventing cycles from hanging validation.
- **Cross-reference stream decode** (#1240): `/Type /XRef` streams are decoded with a cap derived from declared entry count and row width instead of the 256 MiB default decode budget; oversized zero-inflated xref payloads are refused with `Error::Limit`.
- **CLI authoring JSON limits** (#1243): CLI JSON authoring rejects inputs over 16 MiB and trees over 262,144 parsed values before allocation/parsing, while remaining above the library's 65,536-bookmark outline limit.

### Performance

- **Cached stream borrows and in-place text decode** (#1244): `Document::stream_data` reads unfiltered cleartext payloads from the cached object without cloning the stream dictionary, and simple-font decoding appends into the destination `String` (`decode_into`/`pieces_into`) instead of allocating temporary run strings. Native `pages-1000` allocations fell 67,141 → 60,141 (-10.4%), text throughput rose +3.20% and page throughput +1.98%; 133 rendered fixture/corpus pages (pixels + extracted text) stayed byte-identical.
- **Inline calculator shading evaluation** (#1245): `Fast::execute` and `Fast::eval_pair_fixed` are inlined. On `function_based_shading.pdf` page 1, median render fell 3.5595 → 3.3586 ms (-5.6%, 3/3 alternating pairs), with identical pixel hashes across 129 fixture and Tier-A pages.
- **Filter chain input reuse** (#1246): `decode_chain_with_limit` passes the caller's input slice directly to the first filter instead of copying it into a new vector; intermediate stages still allocate only between filters. Native fixture allocations fell 12,436 → 12,425 and allocated bytes 1,227,771 → 1,225,214 (-0.21%), with identical hashes across 133 fixture/corpus pages.

## [1.64.4] — 2026-12-22

### Fixed

- **Short multi-line appearances keep their first line** (#1229): generated multi-line text-field appearances dropped all text when widget height was below the font size because the first baseline was negative; it now clamps to 2 like the single-line path while later lines still stop at the bounding box.
- **XMP whitespace in closing tags** (#1230): XMP element and `rdf:li` parsing now accepts XML whitespace before `>` on closing tags (e.g. `<dc:title>Spaced</dc:title >`) and requires proper name boundaries on opening `rdf:li` tags.
- **Output-intent validation clauses** (#1234): PDF/A-1 now requires `/S /GTS_PDFA1` output intents, and PDF/A-1/2/3 require multiple `/OutputIntents` entries with `/DestOutputProfile` to share the same indirect profile object, with part-appropriate clause reporting and generated damaged/control fixtures.

### Security

- **Extracted text line cap** (#1231): content extraction caps distinct lines at 4096 and returns `Error::TooMany` ("text lines on a page"), stopping an O(n²) `line_index` scan and unbounded line storage from a small content stream.
- **Authored form value caps** (#1232): `set_text`, `set_default`, `set_button` and editable `set_choice` validate values against the 4096-byte reader text limit before any overlay mutation, so authored documents remain readable on reopen and the 4096-byte boundary round-trips.
- **Cumulative output-intent profile budget** (#1236): PDF/A validation caps the `/OutputIntents` walk at 4096 entries and charges decoded `/DestOutputProfile` bytes cumulatively against the document decode limit, avoiding repeated decompression of a reused Flate profile.

### Performance

- **Cached full clip masks on wasm** (#1233): the thread-local all-visible `ClipMask` cache is enabled on wasm with multiple page shapes under an 8 MiB recency budget, avoiding fresh full-page mask allocation/fill per page and annotation reset. Full 132-page wasm bench median **50.98 → 50.78 ms** (every pair faster, ~0.4%); `function_based_shading_cmyk.pdf` ~0.5–0.7% faster; 140 page hashes identical; gzip within budget.
- **Opaque-canvas Normal alpha blend branch** (#1235): `Canvas::blend_rgb_untouched` fast-paths Normal-mode alpha blending on non-group opaque canvases before the generic backdrop/blend path, moving the backdrop-alpha lookup into the group branch with identical arithmetic/order. Focused wasm `alphatrans.pdf` **~2.28 → ~2.23 ms (~2% faster)** across four alternating runs; 140 page hashes identical; gzip within budget.
- **Direct row writes for opaque SMask nearest paint** (#1237): axis-aligned nearest `/SMask` image painting borrows the destination row once and writes the same Normal blend formula directly for full-canvas clips on opaque canvases, avoiding per-pixel bounds/mode/group/index work. Focused native `image-soft-mask.pdf` **~0.074 → ~0.063 ms (~15% faster)** across three alternating pairs (every pair improved); 141 page hashes identical; gzip within budget.

All performance entries preserve rendered output; `pdf2-bench --check` passes within tolerance and the corpus/wasm render histories record the release point.

## [1.64.3] — 2026-12-22

### Fixed

- **Annotation border default width** (#1215): annotation details now default an omitted `/BorderStyle` width to 1 rather than reporting no border, matching PDF viewer rendering; regression/focused tests and docs updated.
- **Folded search offsets and ActualText spacing** (#1214): search result offsets from case-folded text (e.g. `İ` lowercasing) now map back to original character indices instead of returning shifted slices, and `TJ` spacing inside an `/ActualText` span no longer leaks into the extracted line or capture offset.
- **Choice field `/DV` export value** (#1220): `MutableDocument::set_default` on a choice field now resolves `/Opt` by export or display and writes the export value to `/DV`, matching the `/V` fix in #1159.
- **PDF/A-1b Info–XMP synchronization** (#1221): `pdf2 check --profile pdfa-1b` now also compares `/Info /Keywords` with `pdf:Keywords` and `/Info /Creator` with `xmp:CreatorTool` per §6.7.3, reporting mismatches in text/JSON and adding a damaged fixture plus matching control.
- **PDF/A-1 embedded-file ban via `/AF` and `/FS`** (#1224): PDF/A-1 §6.1.11 now reports `/EF` file specifications reached through catalog/page `/AF` and annotation `/FS`, not only `/Names /EmbeddedFiles`; the `/Names` ban moved into the bounded embedded-file walker with a generated damaged fixture and PDF/A-2 control.

### Security

- **Marked-content property resolution cap** (#1217): marked-content property dictionaries and `/ActualText` resolve only dictionary/reference/string values instead of recursively expanding direct arrays; property arrays over 4096 entries are refused with `Error::TooMany` before resolution.
- **Sampled function table budget** (#1218): `/FunctionType 0` sampled tables now charge their unpacked `u32` sample and `f64` value arrays against the document decode limit before allocation, refusing tables that would allocate many times the budget.
- **FunctionType 3 node budget** (#1219): stitching function trees track total visited function objects and return `Error::TooMany` past 4096, stopping a tiny shared DAG from expanding exponentially during parsing.
- **Shared off-screen canvas budget** (#1223): transparency groups, soft masks and annotation appearance groups now reserve against a shared 64 MiB per-render off-screen byte budget with RAII release, gracefully reporting skipped groups/masks instead of allocating over 1 GiB on nested 2048² soft masks.

### Performance

- **Tabulated RGB and gray DCT decode mappings** (#1216): `/DCTDecode` RGB and grayscale channels tabulate their byte `/Decode` mapping once per image (extending the CMYK tabulation) and emit bytes through those tables with identical arithmetic; wasm `alphatrans.pdf` **~3.81 → ~3.64 ms (~4.5% faster)** across ten alternating runs, 138 page hashes identical; gzip within budget.
- **Direct and vertical axial shading fast paths** (#1225): horizontal axial column precomputation now runs before the direct-colour shading path, so direct Gray/RGB/CMYK axial shadings use it, and a matching vertical-axial row fast path is added; non-axis-aligned shadings fall through unchanged. Focused `shading.pdf` page 0 **~1.08 → ~0.11 ms (~10–20×)** and `alphatrans.pdf` page 0 ~37% lower; clean full-bench pairs ~4.5% faster; 139 page hashes identical; gzip within budget.
- **Allocation-free legacy MD5/RC4 password checks** (#1226): MD5 streams full 64-byte blocks directly and pads into a stack tail block instead of allocating per-call padding; legacy R2–R4 password checks reuse a round-key buffer with in-place RC4 and advance the key index without per-byte division. Focused wasm `crypt-r4.pdf`/`encrypted-r4-aes.pdf`/`encrypted-r4-rc4.pdf` opens **~10.8–12.2% faster**; native bench allocations **12,814 → 12,220 (−4.64%)**, bytes −1.69%; 131 page/text hashes identical; gzip within budget.
- **Compact per-run glyph slot map** (#1227): `show_text` replaces its per-run 256-entry `Option<Option<ResolvedGlyph>>` array (~10 KB zeroed each run) with a compact 256-entry `u16` slot map and a reused thread-local glyph list, safe for nested Type 3 text. Native `pages-1000` render **16.27 → 15.71 ms (~3.4% faster)** across three alternating pairs (allocations/bytes unchanged); wasm neutral; 139 page hashes identical; gzip within budget.

All performance entries preserve rendered output; `pdf2-bench --check` passes within tolerance and the corpus/wasm render histories record the release point.

## [1.64.2] — 2026-12-22

### Fixed

- **Flatten preserves annotation opacity and blend mode** (#1200): `flatten_page_annotations` now emits a generated page `/ExtGState` carrying `/ca`, `/CA` and `/BM` around the flattened appearance `Do`, preserving translucent and multiply-blended annotations instead of baking them opaque; generalized resource insertion keeps indirect entries.
- **ActualText and q/Q text state** (#1201): `/ActualText` resolves named `/Resources /Properties` entries and indirect strings instead of falling back to raw glyph codes; `q`/`Q` now save and restore font, size, leading, vertical mode and tracking so text extraction, spans and `T*` placement do not leak past a restored graphics state.
- **Annotation clipping after page content** (#1205): `draw_annotations` now resets to page default graphics state/resources, full clip, empty stacks, default form/soft-mask depth and empty optional-content stack before painting annotations, so unbalanced page-content clip or transform state no longer alters annotations.
- **Nested-resource PDF/A validation** (#1209): PDF/A font checks recurse from page `/Resources` into Form XObject `/Resources` (visited objects, depth 16, budget 1024) and deduplicate fonts by object id, reporting unembedded fonts used only inside forms; PostScript XObject detection moved to the shared resource walker, follows nested forms and reports the correct clause (§6.2.7/§6.2.9) instead of §6.1.3.
- **XMP attribute parsing** (#1210): the XMP attribute metadata reader now rejects prefix mismatches (`xdc:title` no longer satisfies `dc:title`), accepts XML whitespace around `=`, and ignores attribute-looking text inside element bodies.

### Security

- **CLI authoring JSON array caps** (#1203): CLI authoring JSON arrays for named destinations, requirements and geospatial number/string lists are capped at 4096 entries before conversion, avoiding unbounded allocation/validation work.
- **Wasm layer override array cap** (#1204): `renderPageWithLayers`/`renderPageToCanvasWithLayers` validate the JS rule array length (4096 limit) before iterating, closing an unbounded sparse-array loop.
- **Annotation rectangle bounds** (#1206): annotation and link rectangles with finite endpoints but overflowing/infinite width or height are rejected across core markup/text/shape annotations, named-destination links, `set_page_annotation_rect` and CLI `--rect`.
- **Codec image output budgets** (#1207): `/DCTDecode`, `/JPXDecode` and `/JBIG2Decode` now charge the full decoded output (sample bytes, 3 B/pixel RGB raster, colour-key/packed rows) against the document decode limit before decoding, using shared checked arithmetic and per-codec limit errors.

### Performance

- **Mesh triangle row spans** (#1208): mesh shading restricts each triangle row to the conservative intersection of its edges (padded, clamped to the bounding box) while keeping the exact per-pixel barycentric test and paint order; unbounded coordinates fall back to the bounding box. Focused `mesh-shading.pdf` all 5 pages **~1.505 → ~1.277 ms (~15% faster)** across six alternating runs; full 128-page bench **54.42 → 54.21 ms (~0.4%)**; 136 page hashes identical; gzip within budget.
- **Larger streaming fdeflate window** (#1211): streaming image decode uses a 512 KiB transient output window instead of 64 KiB, amortising the 32 KiB back-reference history copy across refills and reducing `Decompressor::read` calls while keeping decoded bytes/limits/errors unchanged. Focused wasm `big-image.pdf` scale 1.0 cold **~4.825 → ~4.776 ms (~1% faster)** across three alternating runs; full 128-page bench median **57.49 → 57.22 ms**; 136 page hashes identical; gzip within budget.
- **Faster revision-6 K1 expansion and CBC chaining** (#1212): `hash_r6` reuses a max-sized K1 buffer filled by `copy_within` doubling instead of per-round zero-fill and 64 slice copies; the single-table AES-128-CBC path keeps the previous ciphertext in four words instead of copying/XORing bytes every block. Focused wasm `crypt-r6.pdf` open+render **2.9915 → 2.8096 ms (−6.08%)** across five alternating pairs (reproduced twice); full 93-document bench **57.06 → 56.69 ms (−0.65%)**; 129 rendered/text hashes identical; gzip within budget.

All performance entries preserve rendered output; `pdf2-bench --check` passes within tolerance and the corpus/wasm render histories record the release point.

## [1.64.1] — 2026-12-22

### Performance

- **Active-row buckets store edge indices** (#1195): raster active-row buckets keep `u32` edge indices instead of copying 48-byte `Edge` records into every touched row; `spans_row_into` resolves edges when building crossings, preserving exact crossing values/order. Focused wasm `book.pdf` **~4.14 → ~3.90 ms (~6%)** across three alternating runs; 129-page hashes identical; gzip within budget.
- **Fast path for axis-aligned rectangle fills** (#1196): single four-line axis-aligned device rectangles fill directly, skipping edge bucketing, crossing sorts and sub-scanline span construction, while coverage uses the same `accumulate_span` arithmetic for identical partial pixels and full-mask opaque interiors use a direct row writer. Alternating 121-page wasm runs **60.45 → 58.80 ms (−2.7%)** and **60.40 → 58.75 ms (−2.7%)**; focused `ccitt_EndOfBlock_false.pdf` −67%, `blend-modes.pdf` −30%, `calibration.pdf` −60%; 121 rendered-page hashes/manifest identical; gzip within budget.
- **Static encoding tables and borrowed font dictionaries** (#1197): base encoding tables are static constants so `Encoding` clones do not allocate except for `/Differences`; simple-font resource lookup and parsing read borrowed cached dictionaries and the unused per-page captures capacity allocation is removed. Native `pages-1000` allocations **82,141 → 67,141 (−18.3%)** and bytes **10.29 MB → 7.61 MB (−26.0%)**; `pages-1000.text_pages_s` **+16.5%**, `pages-200.text_pages_s` **+16.9%**; `objects-65000` allocations unchanged; 121 rendered pages identical; npm gzip +891 B and demo +939 B within budget.

All performance entries preserve rendered output; `pdf2-bench --check` passes within tolerance and the corpus/wasm render histories record the release point.

## [1.64.0] — 2026-12-22

### Added

- **Named destination authoring across core, wasm and CLI** (#1190): adds `NamedDestinationEntry` and shared `/Names /Dests` tree building; `MutableDocument`/`DocumentBuilder` set/clear named destinations, add named-destination link annotations and set named open actions; wasm `PdfBuilder`/`PdfDocument` and CLI `set-named-destinations`, `clear-named-destinations`, `add-link --named-dest` and `set-open-action --dest` expose the same behavior, with overlay-aware lookups and atomic refusals (duplicate/empty names, direct/out-of-range pages, non-finite views, 4096 cap).
- **PDF/A annotation appearance and interactive-form checks** (#1191): new `pdfa-appearance` and `pdfa-form` clause groups enforce required `/AP`, `/AP` keys limited to `/N`, stream vs Button state dictionary rules with bounded inherited `/FT` parent chains, and forbid `/NeedAppearances`, `/XFA` and catalog `/NeedsRendering` with generated clean/damaged fixtures and text/JSON CLI tests.
- **Rendering completeness: colour spaces, high-bit images and annotation opacity** (#1194): adds independent nonstroking/stroking colour-space and pattern state with patterned strokes and solid clears, `/Separation`/`/DeviceN` images, calibrated `/CalGray`/`/CalRGB` through CIE XYZ in paints/images/shadings, 16-bit and 2/4-bit colour-key `/Mask` handling, and annotation `/CA` opacity with `/BM` blend mode; adds `colour-spaces.pdf` and exact-pixel tests.

### Performance

- **Table-based AES-128-CBC for revision-6 password hashing** (#1192): Algorithm 2.B (`hash_r6`) streams K1 through a single-table AES-128-CBC encryptor and reuses fixed buffers per round instead of the fixsliced `aes` crate's two-block batch and per-round allocations; document decryption keeps the constant-time `aes`/`cbc` path. Focused wasm `crypt-r6.pdf` open+render **7.556 → 3.213 ms (−57.5%)** over five alternating pairs; full 121-page bench **60.91 → 57.12 ms (−6.2%)**; 121 rendered-page hashes identical; gzip within budget.

All performance entries preserve rendered output; `pdf2-bench --check` passes within tolerance and the corpus/wasm render histories record the release point.

## [1.63.2] — 2026-12-22

### Fixed

- **Explicit zero widget border width** (#1172): generated form appearances treated an explicit `/BS /W 0` or `/Border [0 0 0]` as absent and painted a default 1 pt `/MK` border; `border_width` now distinguishes `None` from `Some(0)`.
- **Outline flags, open state and Tf pen position** (#1175): outlines now derive `open` from the sign of `/Count`, `italic` from `/F` bit 1 and `bold` from bit 2, and outline authoring writes `/F = (bold << 1) | italic` with open in signed `/Count`; `Tf` no longer rewinds the extraction pen to the line origin, preserving mid-line font-switch span and search geometry.
- **PDF/A font embedding checks** (#1180): Type 3 fonts are no longer falsely reported unembedded; Type 0 composite fonts check their descendant CIDFont descriptor (and PDF/A-4 includes them), with corrected clause reporting for PDF/A-1, -2/3 and -4.
- **Multi-line appearance line endings** (#1181): generated multi-line text-field appearances now split bare CR, LF and CRLF line endings instead of leaving a single line containing a CR control character.

### Security

- **Recovered xref /Size overflow** (#1170): rebuilding a startxref-less xref for an object numbered `4294967295` overflowed `u32` `/Size` (debug panic, release wrap to 0); `/Size` is now computed as `i64`.
- **Authored text caps** (#1173): authored `/Info` text, `/Lang` and form `/DA` are bounded to the 4096-byte reader limit before mutation, `DocumentBuilder::save` refuses >1 MiB XMP metadata, and wasm `PdfBuilder::set_metadata` validates JS string/typed-array length before copying.
- **Whole-image decode output budget** (#1174): the non-downscale image path now checks declared samples plus the 3 B/pixel output raster, colour-key/stencil bits and `/SMask` alpha before decoding or allocating, returning `Error::Limit` for tiny compressed images that would demand huge output.
- **Page box bounds** (#1178): non-finite and overflowing-extent page boxes are rejected in `MutableDocument` and `DocumentBuilder`, and wasm editing rect arguments must be exactly four finite numbers.
- **Tiling pattern work budget** (#1179): a per-render `MAX_TILING_CELLS` budget shared across transparency-group/soft-mask walkers bounds cumulative nested pattern fills, stopping a self-referential tiling pattern on a tiny page from hanging the renderer.

### Performance

- **Tabulated RGB downscale finalisation** (#1187): uniform RGB streaming downscales precompute one byte table per channel and distinct `(row count, column group)` pair when the summed range fits 16,384 and tables fit 512 KiB, using the identical `f64`/`component_to_byte` expression. Focused native `big-image.pdf` **1.511 → 1.391 ms (−8.0%)** across eight alternating pairs (7/8 faster); wasm 118-page bench fixtures **28.60 → 27.57 ms (−3.6%)**, total **61.89 → 60.74 ms (−1.9%)**; 126 page hashes identical; gzip within budget.
- **Pooled raster fill scratch** (#1188): raster `FillScratch` buffers (edges, active rows, crossings, spans, coverage) are recycled in a bounded 4-entry thread-local list so multi-page renders stop reallocating them for the first glyph of each page. Native `pages-1000` **17.078 → 15.026 ms (~12% faster, 58.6k → 66.6k pages/s)** across three alternating pairs; wasm 118-page total **60.72 → 60.20 ms (~0.9%)**; 126 page hashes identical; gzip within budget.
- **Direct-to-bytes calculator shading output** (#1189): two-input direct shading calculators write up to four range-clamped outputs straight into a fixed `[f64; 4]` buffer and convert via `DirectSpace::bytes_in_unit`, skipping the per-pixel output `Vec` clear/extend and separate clamp pass (falling back unchanged otherwise). Focused `function_based_shading.pdf` page 0 **5.66 → 5.40 ms (~5.1% faster)** across five alternating runs; 126 page hashes identical; gzip within budget.

All performance entries preserve rendered output; `pdf2-bench --check` passes within tolerance and the corpus/wasm render histories record the release point.

## [1.63.1] — 2026-12-22

### Performance

- **Tabulated CMYK DCT sample decode** (#1182): the CMYK32 JPEG path computes its byte `/Decode` mapping through a per-image 4×256 `f64` table instead of repeating divide/remap/clamp/invert per channel per pixel, passing the same values to `Color::from_cmyk` in the same order. Focused native `cmykjpeg.pdf` **0.391 → 0.352 ms (−10.0%)** across three alternating pairs (every pair faster); 126 wasm page hashes identical; gzip within budget.
- **Fixed calculator scratch slots** (#1183): `EvalScratch::numbers` is a fixed `[f64; 256]` array passed directly to compiled calculator evaluation instead of a resized `Vec`, removing capacity/bounds checks and slice construction while preserving instruction order/arithmetic. Full 118-page wasm runs: base `61.75/61.83/61.93/62.16` → `61.35/61.52/61.89/61.75 ms` (3 of 4 faster, median ~0.4%); `function_based_shading.pdf` 5 of 6 pairs faster by 0.3–1.6%; 126 page hashes identical; gzip within budget.
- **Mesh shading barycentric and colour loop** (#1184): hoists per-triangle barycentric edge deltas and per-row y offset (same arithmetic/order), writes direct Gray/RGB/CMYK triangle components straight to bytes without a mixed `Vec`, removes double RGB/Gray clamps, and stores the painted mask as bytes instead of `Vec<bool>`. Focused `mesh-shading.pdf` all 5 pages **~2.055 → ~1.575 ms (~24% faster)** across four alternating runs; 125 page hashes identical; gzip within budget.

All performance entries preserve rendered output; `pdf2-bench --check` passes within tolerance and the corpus/wasm render histories record the release point.

## [1.63.0] — 2026-12-22

### Added

- **Authoring parity: PDF 2.0 metadata, attachments and catalog controls** (#1166): new-document authoring gains embedded and page-associated files (`DocumentBuilder::attach_file`, `attach_file_with_relationship`, `attach_file_to_page` and matching wasm `PdfBuilder::attachFile*`), page `/Measure` and `/VP` geospatial dictionaries with clear methods, page `/PieceInfo` authoring, catalog `/Requirements`, and catalog `/Lang`, `/MarkInfo /Marked` and `/OpenAction` setters across core, wasm and CLI (`set-language`, `clear-language`, `set-marked`, `set-open-action`, `clear-open-action`). Includes round-trip/refusal tests, wasm/CLI checks and updated README/FEATURES/SPEC-MAP/ledger.
- **PDF/A validation completion** (#1167): `check --profile pdfa-1b|2b|3b|4` adds five clause groups: stream external-file/unknown/LZW/non-Identity-Crypt checks, optional-content restrictions/uniqueness, metadata stream structure and XMP header attributes, PDF/A-4 XMP schema rules, and embedded-file `/F`/`/UF`/`/AFRelationship`/MIME subtype checks. Adds generated damaged fixtures, text/JSON CLI tests and clean/cyclic controls.
- **Complete link and open-action parsing** (#1165): structured parsing of `/GoToR`, `/Launch`, `/Thread`, `/Hide` and `/Named` actions (remote pages/destinations, file specs, thread references, field lists and names) through a new public `Action`/`LinkDetail` API and `Document::link_actions*`/`open_action_detail`, CLI `links`/`open-action` text+JSON and wasm `links()`/`openAction()`; unmodelled actions remain reported as other without misreading. Existing public `LinkAction` (`Uri`/`GoTo`/`Other`) and its methods are unchanged for semver compatibility.

### Performance

- **Axis-aligned nearest fast path for masked/blend images** (#1168): `Image::paint_with` precomputes source and `/SMask` indices per column/row for axis-aligned nearest images with masks, blend modes, fill alpha or non-full clips, removing per-pixel inverse/clamp/round work while keeping identical coverage arithmetic. `blendmode.pdf` ~35% faster, `image-soft-mask.pdf` ~59% faster, `alphatrans.pdf` ~5% faster across three alternating runs; 122-page hashes identical; gzip within budget.
- **Horizontal axial shading column precomputation** (#1169): non-direct colour-space horizontal axial shadings on axis-aligned transforms evaluate `colour_at` once per column and reuse the RGBA row for opaque full-coverage spans, preserving generic arithmetic/blend behaviour. Focused `separation.pdf` page 0 **1.37 → 0.064 ms (~22×)** and full 114-page wasm bench median **67.61 → 66.13 ms (~2.2%)**; 122-page hashes identical; gzip within budget.

All performance entries preserve rendered output; `pdf2-bench --check` passes within tolerance and the corpus/wasm render histories record the release point.

## [1.62.2] — 2026-12-21

### Fixed

- **Page box inheritance** (#1156): `page_boxes` inherited `/TrimBox`, `/BleedBox` and `/ArtBox` from ancestor `/Pages` nodes, but PDF Table 30 makes only `/MediaBox`, `/CropBox`, `/Resources` and `/Rotate` inheritable. Pages without their own trim/bleed/art box now fall back to their effective `/CropBox` instead of an ancestor box.
- **Choice field `/V` for display labels** (#1159): `MutableDocument::set_text` on a choice field given an option display label wrote the label into `/V` while `/I` pointed at the option index. It now resolves `/Opt` by export or display and stores the matched export value, matching `set_choice`; unmatched editable values are unchanged.
- **Image masks on DCT/JPX/JBIG2 images** (#1162): those decoders now run the shared image-mask application path, honouring image-level `/SMask` and stencil `/Mask` streams instead of silently painting the image opaque; DCT colour-key `/Mask` arrays remain pre-`/Decode` sample masks.

### Security

- **PDF/A field-tree traversal bound** (#1157): the AcroForm field walk in the PDF/A validator now deduplicates visited field objects and spends the work budget on every visited field, stopping a tiny cyclic field tree from expanding exponentially and hanging `check --profile pdfa-*`.
- **Stream filter reference depth** (#1158): resolving `/Filter` references on a legacy-encrypted stream could recurse through `get_object` → decrypt → resolve until stack overflow; resolution now uses the existing `MAX_RESOLVE_DEPTH` guard and returns `Error::Malformed` ("stream filter references nested too deeply").
- **ClipMask dimension bounds** (#1160): `ClipMask::all`/`none` now apply the same 16384 px/side and 64 MiB limits as `Canvas::new` using checked arithmetic, preventing capacity overflow on the public constructors and a huge-`/MediaBox` constant-shading panic where the walker's mask outgrew the bounded canvas.

### Performance

- **Image alpha paint fast path** (#1155): the general alpha/blend path hoists `mask.covers_all` instead of a per-pixel mask lookup and reads soft-mask alpha through `BYTE_VALUE` instead of dividing by 255 per pixel. Focused `blendmode.pdf` 1.2–2.8% faster and `image-soft-mask.pdf` 3.6–3.9% faster across three alternating runs; 122-page hashes identical.
- **Idempotent full-canvas solid fills** (#1161): `Canvas` tracks a known uniform RGBA fill, returns immediately on opaque Normal full-mask fills with the same colour, and fills changed full-canvas solids via geometric-doubling `copy_within` copies. Focused `axial_shading_many_inputs.pdf` page 0 **4.36 → 0.30 ms (~14.5×)** and full 114-page wasm bench **70.2 → 66.2 ms (~5.7%)** across three alternating pairs; 122 page hashes identical; gzip within budget.
- **Uniform-run RGB downscale path** (#1163): streaming downscale normalises empty target columns and uses a fixed 12-byte run walk for exact integer downscales with a contiguous source run. Focused native `big-image.pdf` render **1.643 → 1.511 ms (−8.0%)** across five alternating pairs (every pair faster); 122 wasm page hashes identical; npm/demo gzip within budget and wasm bench not regressed.

All performance entries preserve rendered output; `pdf2-bench --check` passes within tolerance and the corpus/wasm render histories record the release point.

## [1.62.1] — 2026-12-21

### Fixed

- **Image-level `/SMask` and stencil `/Mask` on DCT/JPX/JBIG2 images**: those codecs returned from the image decoder before the generic mask handling, so a JPEG's `/SMask` (and a stream `/Mask` stencil) was silently ignored and the image painted at full opacity. They now apply through the same mask path as other images; `tests/dct.rs#a_dct_image_soft_mask_hides_black_samples` pins a CMYK JPEG with a half-black `/SMask` (white half visible, black half hidden).

### Performance

- **Mesh shading raster loop and full-mask clip rebuild** (#1150): mesh painting now takes a full-mask/opaque fast path with direct row writes (`row_bytes_mut`), no per-pixel coverage division or bounds checks, hoisted degenerate-denominator skips and direct RGB/Gray/CMYK byte conversion; clip masks whose parent is full rebuild covered spans directly instead of cloning the whole page mask. Wasm `mesh-shading.pdf` all 5 pages **~2.43–2.60 → ~2.04–2.21 ms (~15–16% faster)**, `function_based_shading_cmyk.pdf` page 1 **~7.3–7.8 → ~7.3–7.6 ms (~3–4% faster)**, full 112-page bench **64.42/64.34/64.67 → 63.25/63.76/63.47 ms (~1.5%)**; 120 page hashes identical; budgets pass.
- **Linear-scan standard-14 glyph cache** (#1151): the bounded thread-local Base14 cache now scans a small `Vec` comparing `Encoding` directly instead of hashing and cloning the 256-entry `Encoding` on every page/font load, while preserving the public `Hash` implementation. Native release corpus (`PDF2_CORPUS=corpus/tier-a`, 3 alternating pairs): `pages-1000` **19.71 → 17.77 ms (−9.9%)**, `pages-200` **3.68 → 3.31 ms (−10.0%)**, `pages-100` **1.80 → 1.63 ms (−9.2%)**, fixtures **10.91 → 10.62 ms (−2.6%)**, total sum **64.82 → 62.12 ms (−4.2%)**; 120 wasm page hashes identical; npm/demo gzip within budget.
- **Avoid page resource and content stream clones in render setup** (#1152): `/Contents` array lookup uses `with_object` without cloning page content, `page_user_unit` reads `/UserUnit` through `with_object`, and `Walker`/Type 3/pattern cells share `Rc<Dictionary>` resources instead of deep-cloning resource dictionaries per `Do`/`gs`/`cs`/`scn`/`sh`/pattern/Form/Type 3 operation. Clean 3 alternating 15-run wasm pairs: total median **71.27 → 71.09 ms**, fixtures **30.70 → 30.51 ms**, corpus **40.83 → 40.52 ms** (candidate lower in all 3 pairs); 122 page hashes identical; gzip shrinks ~410 B npm / ~1,097 B demo.
- **Fast exact-length wasm byte-buffer returns** (#1153): added `u8_array`/`u8_clamped_array` helpers (exact-length typed array + `copy_from`/V8 `set` memcpy) and routed `renderPageWithLayers`, `renderPage`, `PdfBuilder.save`, incremental edits, `streamData`, `pageContent`, `attachmentData`, `associatedFileData` and `outputIntentProfile` through them instead of `Uint8*Array::from(&[u8])`. On the 9.5 MB `function_based_shading_cmyk.pdf` page 1, `renderPageWithLayers` drops **12.14/12.44/13.87 → 7.36/7.57/8.92 ms (1.56–1.65× faster)** in three alternating 50-render runs; layered bytes equal `renderPage(1, 1.0)` and all 122 page hashes are identical; npm/demo gzip within budget.

All performance entries preserve rendered output; `pdf2-bench --check` passes within tolerance and the corpus/wasm render histories record the release point.

## [1.62.0] — 2026-12-21

### Added

- **New-document authoring parity across Rust, wasm and CLI** (#1143): `DocumentBuilder` gains `set_document_page_mode`, `set_document_page_layout`, `clear_page_labels`, `set_page_rotation` and `set_page_media_box`/`crop`/`trim`/`bleed`/`art` with validation, normalisation and unchanged-on-refusal behavior. The wasm `PdfBuilder` gains viewer preferences, page labels, outlines, page rotation, all five page boxes and catalog page mode/layout (with clear methods and strict JS argument parsing shared with editing), and `PdfBuilder::save` now writes Info fields through `DocumentBuilder::set_info_fields`. The CLI adds `set-viewer-preferences`, `clear-viewer-preferences`, `clear-page-labels`, `set-page-mode` and `set-page-layout`; tests, README/SPEC-MAP/FEATURES docs and measured wasm budgets updated.
- **PDF/A profile validation clauses** (#1142): `check --profile pdfa-1b|2b|3b|4` adds bounded checks for ExtGState transfer/halftone keys, transparency and blend modes, image and Form/XObject constraints, profile-specific actions and annotation subtypes/flags; includes a bounded resource/action/annotation walker and generated damaged fixtures for PDF/A-1b, -2b and -3b, plus text/JSON CLI tests and cycle/limit refusal coverage.
- **Per-stream `/Crypt` filters** (#1144): stream decoding now supports the PDF `/Crypt` filter with `/DecodeParms /Name` resolution against `/Encrypt /CF` crypt filters (Identity/None, RC4/V2, AESV2 and AESV3), correct filter-chain ordering and refusal of unknown/invalid names or unencrypted documents; incremental edit re-encryption and `/Metadata` handling are preserved. Adds generated `crypt-r4.pdf`/`crypt-r6.pdf` fixtures and decode/edit round-trip tests.

### Performance

- **Shared standard-14 glyph caches** (#1146): bundled Liberation face glyph caches (outlines, cmap results, code→glyph entries and local bounds) are now shared per thread and keyed by `(face, Encoding)` with a bounded 32-entry cache instead of reparsing per page. Native release corpus (`PDF2_CORPUS=corpus/tier-a`, 5 runs, alternating pairs): `pages-1000` **26.91 → 19.66 ms (~27%)**, `pages-200` **5.00 → 3.70 ms (~26%)**, `pages-100` **2.50 → 1.82 ms (~27%)**, fixtures **12.09 → 11.72 ms (~3%)**, corpus **24.67 → 23.87 ms (~3%)**, total sum **76.32 → 67.13 ms (~12%)**; every pair improved on the page groups; focused renderer tests and output path unchanged.
- **Streaming image downscale row-local accumulation** (#1147): large-image box-filter downscale now finalizes each target row while streaming, precomputes byte column runs, memoises inverse sample counts per distinct column count, unrolls common 1–4 pixel RGB runs and drops a redundant clamp before byte conversion, preserving arithmetic order. Wasm `big-image.pdf` scale 1 cold render **~7.49–7.74 → ~6.47–6.77 ms (~10–14% faster in every alternating pair)**; full 108-page bench median **66.52 → 65.69 ms (~1.2%)**; 117 page hashes identical; gzip within budget.

All performance entries preserve rendered output; `pdf2-bench --check` passes within tolerance and the corpus/wasm render histories record the release point.

## [1.61.2] — 2026-12-21

### Fixed

- **TJ adjustment pen tracking** (#1135): `TJ` horizontal adjustments now move the extraction pen for every adjustment, including positive kerning and negative values below the word-gap threshold, not just wide word gaps. Span bounds and search-match rectangles now match the rendered glyph positions (`[(A) -150 (B)]` at 10 pt: width `15.0` → `16.5`; `[(A) 200 (B)]`: `15.0` → `13.0`), with spaces still synthesized only for wide negative gaps.
- **`/Rotate 270` page transform** (#1136): the base matrix for 270° pages mapped `(x, y)` to `(y1 - y, x - x0)`, vertically mirroring the page and swapping top/bottom bands on shifted MediaBoxes. The transform now maps to `(y1 - y, x1 - x)`; generated `rotate-270.pdf` matches poppler 26.12.0 at every probe.
- **Flatten respects annotation `/OC`** (#1137): `flatten_page_annotations` now evaluates optional-content visibility with the same default-configuration rules as rendering, skipping hidden annotations instead of baking them into page content and leaving them in `/Annots`. Regression raster is byte-identical before/after; adds the library `OcVisibility` evaluator, updates wasm budgets with measured numbers, and documents the duplication with the renderer's gating.

### Security

- **Wasm `setPageLabels` allocation bound** (#1134): `PdfDocument.setPageLabels` checked the raw JS array length only after allocating `Vec::with_capacity`; a sparse `new Array(2 ** 32 - 1)` trapped/OOMed before the library's 4096-range refusal. It now validates through the shared `array_len`/`MAX_ARRAY_ENTRIES` guard before allocating; `check-editing.mjs` asserts the refusal.
- **Cross-reference stream entry bound** (#1138): a compressed `/Type /XRef` stream could expand to the decode limit and allocate a `BTreeMap` for hundreds of millions of `/Index` entries before any object was fetched. `parse_xref_stream` now refuses total `/Index` counts above `MAX_XREF_ENTRIES = 1 << 20` with `Error::TooMany` before decoding or allocating; regression in `tests/xref_streams.rs`.
- **Form widget style array bound** (#1139): form widget `/MK` style/icon array resolution now caps array lengths before resolving entries, closing an unchecked allocation/resolution path with a dedicated `form_mk_cap` regression test; also keeps the library `no_std` clean with the `alloc::string::String` import in `form_style.rs`.

### Performance

- **Simple-font glyph memoisation** (#1140): `show_text` memoises resolved glyph, contour and local bounds by code in a per-font shared cache, paying encoding/cmap/bounds work once per code per page. Five alternating wasm pairs (`bench.mjs --runs 9`, 108 pages, macOS arm64 M3): total median **66.08 → 65.62 ms**, fixtures **24.79 → 24.34 ms (~1.8%)**; native `book.pdf` single page **2.50 → 2.19 ms (~12%)**; 116 rendered page hashes identical; npm gzip 981,137 B wasm / 1,002,457 B total within budget.
- **Bilinear image paint byte table** (#1141): `paint_axis_aligned_interpolated` uses the existing `BYTE_VALUE` lookup table instead of 12 per-pixel `f64::from(byte) / 255.0` divisions, preserving operation order. Wasm focused: `big-image.pdf` warm cached paint **1.18 → 0.93 ms (~21%)**, scale 2 **4.65 → 3.65 ms (~21%)**; 116 page hashes identical; npm gzip 1,000,654 B within budget.
- **Column-constant shading row fast path** (#1145): detects shading functions that depend only on input 0 (Type 2 exponential, Type 3 stitching, single-axis Type 0 sampled and flattened Type 4 calculator programs), precomputes column colours once and memcpys whole RGBA rows for opaque full-coverage spans; generic opaque rows also write through `Canvas::row_bytes_mut`. Wasm `function_based_shading.pdf` page **7.167 → 6.398 ms (~10.7%)**; full 108-page bench **67.15 → 66.09 ms (~1.6%; 3 alternating pairs)**; CMYK page unchanged; 116 page hashes identical; gzip within budget.

All performance entries preserve rendered output; `pdf2-bench --check` passes within tolerance and the corpus/wasm render histories record the release point.

## [1.61.1] — 2026-12-21

### Performance

- **Axis-aligned interpolated image painting** (#1129): `Image::paint_with` now fast-paths axis-aligned, opaque, unmasked, full-coverage, Normal-blend images painted with bilinear interpolation (the cached-image path at non-1:1 tiers): per-column/row bilinear indices and weights are precomputed and RGBA rows written directly with the same arithmetic order as `sample_with`/`mix`/`to_bytes`; the existing nearest fast path is unchanged. Measured 5 alternating wasm package pairs (`bench.mjs --runs 9`, 108 pages; 3 clean pairs): total median **72.68 → 69.31 ms (−4.6%; savings 2.44/3.37/2.50 ms)**, fixtures **28.74 → 27.29 ms (−5.0%)**, corpus **43.97 → 42.26 ms (−3.9%)**; 115 rendered page hashes identical; npm gzip +594 B.
- **Separable blend dispatch once per pixel** (#1130): moved the separable blend implementation into `canvas/blend.rs` as `separable_rgb(mode, backdrop, source)` and replaced three per-channel dispatches in `Canvas::blend_rgb_untouched` with one mode dispatch per pixel, keeping arithmetic order. 8 alternating wasm pairs (6 clean): total **69.21 → 68.92 ms (−0.4%)**, corpus **41.84 → 41.51 ms (−0.8%)**, fixtures −0.5%; wasm raw −3,345 B / gzip **−758 B**; 118 rendered page hashes identical.
- **Exponent-one shading functions** (#1131): Type 2 exponential shading functions no longer call `powf(x, exponent)` when `exponent == 1.0`; they return `x` directly (clamped `[0,1]` output bit-identical), keeping 0 → 1 and other exponents on `powf`. 3 alternating wasm pairs: total **69.58 → 66.78 ms (−4.0%; every pair 2.0–3.5 ms faster)**; 116 rendered page hashes identical; npm gzip +921 B within budget.

All performance entries preserve rendered output; `pdf2-bench --check` passes within tolerance and the wasm/corpus render histories record the release point.

## [1.61.0] — 2026-12-21

### Added

- **DocumentBuilder metadata, navigation and outline authoring** (#1124): new-document creation now supports `set_info_fields(&DocumentInfo)` (written into `/Info` including encrypted saves), `set_viewer_preferences(&ViewerPreferences)`, `set_page_labels(&[PageLabelRange])` (sorted `/PageLabels` `/Nums` with validation) and `set_outlines(entries)` (nested `/Outlines` with generated page-object destinations and empty-title refusal). Shared Info/ViewerPreferences/PageLabels/outline writers keep `MutableDocument` validation and existing editor behavior unchanged; seven round-trip/refusal/encrypted tests cover the new surface.
- **CLI page image and font inspection** (#1126): `pdf2 images <file> [--page n|--all] [--json]` lists page `/Resources /XObject` image entries and inline images (dimensions, bits, colour space, filters, mask summary, predictor, interpolate, inline flag) and `pdf2 fonts <file> [--page n|--all] [--json]` lists font resources (name, object id, subtype, base font, encoding, embedded program, ToUnicode, widths/descendants). Resolution is cycle/depth-guarded with resource-entry limits; inline image scanning handles abbreviated keys and safe `EI` scanning; fixture/corpus/refusal/JSON tests added and CLI docs updated.
- **Wasm `PdfBuilder` document creation API** (#1125): browser code can create PDFs with `new PdfBuilder()`, `addPage(width?, height?, content?)` (default 612×792, finite positive ≤14,400 pt, string or `Uint8Array` content), `pageCount()` and `save()` returning `Uint8Array`; Info field setters/`setInfoFields`, validated dates, XMP `setMetadata`/`clearMetadata` (1 MiB cap) and reusable builder state. Added Node checks covering round-trip open/edit/render/text, metadata and refusals; wasm README documents the API and budgets stepped to 988/1132 KiB for the writer linkage (measured local npm 997,305 / demo 1,138,700 gzip).

### Performance

- **Wasm luminosity rounding** (#1127): `Canvas::multiply_luminosity` called `f64::round()` per group pixel (out-of-line `$round` on wasm32). Added target-aware `round_byte` (wasm32 exact floor/half-step, native hardware round) and used it for coverage scaling. Measured 5 alternating baseline/after wasm package pairs (`bench.mjs --runs 9`, 108 pages): total median **72.91 → 71.81 ms (−1.5%; 3/5 pairs faster)**, `soft-mask.pdf` page **0.77 → 0.69 ms (~−11%)**; 116 rendered page hashes identical, gzip +19 B.

All performance entries preserve rendered output; `pdf2-bench --check` passes within tolerance and the wasm render history records the release point.

## [1.60.2] — 2026-12-21

### Fixed

- **CLI EPSG integer boundary** (#1114): `authoring_json::integer_or_null` accepted 2^63 because `i64::MAX as f64` rounds to 9223372036854775808.0 and then saturated to `i64::MAX`; it now requires finite/integral values below that bound while keeping `i64::MIN` accepted, matching wasm. Regression covers refusal of 9223372036854775808 and round-trip of the largest representable f64 integer.
- **CLI flat outline page shorthand** (#1115): `set-outlines` now accepts a positive integer top-level `page` as a `/Fit` destination matching wasm `setOutlines`, and rejects non-positive/non-integer/out-of-range values or `page` combined with `destination`.
- **Atomic mutable form authoring** (#1119): `MutableDocument::set_text`, `set_choice`/`set_choice_with_need_appearances`, `regenerate_form_appearances` and `paint_field_appearance` now run in nested overlay transactions with rollback. A late refusal (direct `/AcroForm` dictionary, NeedAppearances failure, or a failing later widget) leaves `changes()`, `next_object()` and `save_incremental()` untouched instead of persisting partial `/V`, `/I` or `/AP` writes.

### Security

- **Wasm JS authoring input caps** (#1117): JS-to-PDF converters now cap array/object lengths (4096), total value nodes (65536) and recursion depth (64) before `Vec::with_capacity` or traversal, matching library outline limits (depth 64/total 65536). Sparse `new Array(2**32-1)` and deep/cyclic outline inputs are refused cleanly instead of pre-allocating gigabytes or overflowing the stack.
- **Image downscale accumulator budgets** (#1120): every image downscale allocation is checked against `Document::decoded_limit()` with checked arithmetic before allocation — whole-image accumulators (40 B/cell), streaming accumulators (columns/rows/sums/pixels), and image-mask native/target buffers (2 B/native + 4/12 B/target cell). A 1-bit 16384×16384 image that previously passed the decoded limit and allocated ~8.6 GiB now returns `Error::Limit` naming the allocation.
- **Public Canvas dimension bounds** (#1121): `Canvas::new`/`Canvas::transparent` replace unchecked `width * height * 4` with `bounded_dims` (max 16384 px/side, 64 MiB total, proportional scaling, zero side empty), preventing debug panics and release wrap/under-allocation for `u32::MAX` dimensions.

### Performance

- **Wasm blend round libcalls removed** (#1116): `Canvas::blend_rgb_untouched` and `blend_normal_untouched` now use `component_to_byte`, which is target-aware (wasm32 libcall-free floor/half-step; native hardware round). Measured 5 alternating wasm package pairs (`bench.mjs --runs 9`, 108 pages): total **74.69 → 72.84 ms (−2.5%)**, corpus **44.76 → 43.61 ms (−2.6%)**, fixtures −1.0%; native paired `pdf2-bench`: fixtures **14.80 → 14.44 ms (−2.44%)**, corpus **26.08 → 25.54 ms (−2.05%)**; 118/118 rendered pages byte-identical.
- **RGB image downscale finalize specialization** (#1118): `from_stream_downscaled` specializes unindexed 3-component DeviceRGB finalize (unrolled component loop, hoisted decode spans, reused inverse sample count, direct `component_to_byte`) while keeping generic paths. Measured 5 alternating wasm pairs: total **73.30 → 72.77 ms (−0.7%; every pair positive)**, fixtures **29.01 → 28.21 ms (−2.8%)**, `big-image.pdf` **10.27 → 9.15 ms (−10.9%)**; 115 page hashes identical.
- **Chunked shading coverage scan** (#1122): sampled-shading opaque row paths compare coverage bytes 8 at a time via `as_chunks::<8>()` instead of per-byte `iter().all()`. Measured 5 alternating wasm pairs: total **73.18 → 72.39 ms (−1.1%)**, corpus **44.15 → 43.49 ms**, direct CMYK page **8.30–8.37 → 7.50–7.75 ms (~−10%)**; native paired `corpus.render_pages_s` **+1.65%**, focused CMYK **+5.8%**; 216 page hashes identical.

All performance entries preserve rendered output; `pdf2-bench --check` passes within tolerance and the wasm render history records the release point.

## [1.60.1] — 2026-12-21

### Performance

- **Wasm sampled-shading round removal** (#1107): `byte_in_unit` replaced three per-pixel `f64::round()` calls (out-of-line `$round` helpers on wasm32) with a bit-identical floor formula. Measured with 5 alternating baseline/after wasm package pairs (`node crates/pdf2-wasm/bench.mjs --runs 9`, 108 pages): corpus **61.66 → 50.15 ms (−18.7%)**, total **99.00 → 87.63 ms (−11.7%)**; npm gzip −567 B; 118/118 rendered pages byte-identical.
- **Mesh shading triangle bounding-box painter** (#1108): `paint_mesh` now walks each triangle over its own device-space bounding box with a painted-pixel bitset instead of testing every mesh pixel against every triangle; first-containing-triangle precedence, barycentrics and blending are unchanged. 10 alternating wasm pairs: total **100.35 → 95.82 ms (−4.5%)**, fixtures **37.41 → 34.01 ms (−9.1%)**; `mesh-shading.pdf` type-6 patch **4.11 → 0.96 ms**, type-7 **2.31 → 1.40 ms**; npm gzip +134 B; 115 page hashes identical.
- **Image paint fast path** (#1109): axis-aligned, opaque, nearest-sampling image paints with a full mask now precompute source column/row indices and write directly through a canvas row slice; all other images keep the general path. 5 alternating wasm pairs: total **98.97 → 95.60 ms (−3.4%)**, fixtures −2.7%, corpus −4.1%; native paired benchmarks: `corpus.render_pages_s` **+2.6%**, `fixtures.render_pages_s` **+4.3%**, allocations unchanged; 220 rendered page hashes identical.
- **Glyph active-edge buckets** (#1110): the rasterizer now buckets active edges for every outline with more than 4 edges (previously only >8 rows), so short `book.pdf` glyph outlines scan only edges crossing each row; bucket iteration uses direct slices. 5 alternating wasm pairs: fixtures **37.48 → 35.86 ms (−4.3%)**, total **99.58 → 97.67 ms (−1.9%)**, `book.pdf` warm render **~6.8–7.0 → ~5.6 ms (−20%)**; native paired benchmarks: fixtures **−7.0%**, corpus **−6.8%**, standalone book render **−33%**; 118 page hashes identical.
- **Color component byte conversion** (#1111): `component_to_byte` now clamps, scales, floors and half-steps instead of calling `f64::round()` (a wasm libcall); moved to `canvas/convert.rs`. 7 alternating wasm pairs: total **88.13 → 84.76 ms (−3.8%)**, fixtures **−6.2%**, corpus −2.2%, `big-image.pdf` **12.05 → 10.91 ms (−9.5%)**; npm gzip +435 B; 115 page hashes identical.
- **Scaled shading byte truncation** (#1112): `byte_in_unit` casts `(value * 255.0) + 0.499_999_999_999_999_94` through `u32` to `u8`, removing the `frintm` plus saturating-clamp sequence per channel. 5 alternating wasm pairs: total **98.74 → 84.92 ms (−14.0%; every pair −12.9…−14.5 ms)**, corpus **61.69 → 47.64 ms (−22.8%)**; native paired `corpus.render_pages_s` **+3.0%**, focused CMYK page **+8.1%**, page-2 **5.866 → 5.343 ms (−8.9%)**; wasm gzip **−1,776 B**; 218 page hashes identical.

All performance entries preserve rendered output; `pdf2-bench --check` passes within tolerance and the wasm render history records the release point.

## [1.60.0] — 2026-12-21

### Added

- **Wasm render-time tracking** (#1101): `crates/pdf2-wasm/bench.mjs` loads the wasm-opt packaged web artifact in Node via `initSync` and records the median of 7 render passes over the 81 plain fixtures and 27 Tier A corpus pages, plus module load time and raw/gzip size. It writes `docs/wasm-render-time-history.json`, current/report JSON/Markdown/SVG files and a README history table/graph beside the corpus report; `scripts/release.sh` records one point per release and the `wasm package` CI job publishes the report artifact. The seeded 1.59.1 baseline is 134.5 ms across 108 pages (fixtures 52.3 ms, corpus 82.2 ms).
- **Wasm optional-content layer selection and demo controls** (#1103): `PdfDocument.layers()` and `layerConfiguration()` expose declared `/OCGs` and the default `/D` configuration; `renderPageWithLayers`/`renderPageToCanvasWithLayers` accept validated ordered `{name|id, visible}` overrides and use new cached override entry points (`render_page_with_override_cached`, `render_page_number_with_override_cached`). The demo adds a Layers panel that updates page, thumbnails, continuous pages, minimap and PNG export, with a bundled optional-content sample and Chrome-driven tests.
- **Wasm authoring parity** (#1102): `setChoice`, `regenerateFormAppearances`, `setOutlines`/`clearOutlines`, `setPageMeasurement`/`clearPageMeasurement`, `setPageGeospatial`/`clearPageGeospatial`, `setRequirements`/`clearRequirements` and `setPagePiece`/`clearPagePiece` return incrementally updated bytes with strict JS shape validation and round-trip tests.
- **CLI authoring expansion** (#1104): new `set-choice`, `regenerate-form-appearances`, `set-measurement`/`clear-measurement`, `set-geospatial`/`clear-geospatial`, `set-requirements`/`clear-requirements` and `set-piece-info`/`clear-piece-info` commands with JSON inputs matching the reader shapes; `MutableDocument::set_choice_with_need_appearances` is public and `clear_page_piece` clears one application while preserving siblings.

### Performance

- **Wasm render pixel copy** (#1105): `renderPage` now allocates the exact `Uint8ClampedArray` length and copies with `copy_from` so wasm-bindgen emits `set()` (a V8 memcpy) instead of copying element-by-element from a `Uint8Array` view. Measured with `node crates/pdf2-wasm/bench.mjs --runs 9` over 108 pages (7 alternating baseline/after pairs, macOS arm64 M3): total render **139.67 → 99.12 ms (-29.0%)**, fixtures 54.33 → 37.20 ms (-31.5%), corpus 85.47 → 61.83 ms (-27.7%); every pair was 39.2–41.7 ms faster. All 115 hashed rendered RGBA pages are byte-identical, allocations/API unchanged and npm gzip grew +133 B.

All performance entries preserve rendered output; `pdf2-bench --check` passes within tolerance.

## [1.59.1] — 2026-12-21

### Fixed

- **Annotation authoring validation and atomicity** (#1091): `set_page_annotation_contents`/`subject`/`title` now enforce the 4096-byte reader ceiling and `set_page_annotation_rect` rejects non-finite coordinates; `add_uri_link_annotation` and `add_link_annotation_with_view` validate URI, rect, page, editable `/Annots` and the 4096-annotation cap before allocating, so refused calls leave `changes()`/`next_object()` untouched.
- **Composite word spacing and UTF-16 ToUnicode** (#1092): horizontal composite-font extraction now applies `Tw` to single-byte code 32 (matching ISO 32000-2 §9.3.3 and vertical handling) so span/search positions reflect the advance; even-length `/ToUnicode` UTF-16BE destinations decode surrogate pairs into supplementary characters instead of replacement characters.
- **Incremental overrides and CLI annotation indexing** (#1098): appended classic trailers no longer copy xref-stream/hybrid-only keys or stale `/XRefStm` (hybrid incremental saves reopen unrepaired); `/ObjStm` loading caches a compressed member only when the active xref still maps it to that stream, so newer uncompressed incremental objects are not overwritten; CLI `add-annotation` computes the raw `/Annots` index including malformed entries.

### Security

- **Geospatial array cap before resolution** (#1093): direct `/Measure` arrays (`/GPTS`, `/Bounds`, `/LPTS`, `/PCSM`, `/PDU`) check the 4096-entry ceiling before resolving entries, preventing repeated cloning of referenced objects past the cap.
- **Embedded name-tree node budget** (#1094): `collect_embedded` now enforces a 65,536 total-node budget shared across the walk, preventing exponential work from crafted shared-reference `/EmbeddedFiles` trees during attachment editing.
- **Bounded dash phase normalization** (#1097): non-finite dash entries/phases are filtered or treated as phase 0 and finite phase is reduced modulo the pattern total once, preventing unbounded render loops from huge or overflowing dash phases.

### Performance

- **Compiled slot-addressed calculator functions** (#1095): Type 4 PostScript calculator programs compile to flat slot-addressed instructions with constant folding and an interpreter fallback for dynamic/procedure programs; measured macOS arm64 (`PDF2_CORPUS=corpus/tier-a pdf2-bench --runs 10`, 5 paired alternating release builds, medians) corpus 28.29 → 27.45 ms (-2.97%), all 27 corpus PNG hashes identical, fixtures/pages/stream within noise.
- **Lexer literal-string and name fast paths** (#1096): unescaped simple strings copy in one allocation and regular names copy directly with unchanged general fallbacks; measured (`pdf2-bench --runs 10`, 3 alternating pairs, medians) `stream-1mb` read +11.3%, text +10.9%, allocations -9.6%, alloc bytes -10.0%; fixtures read +2.8%/text +3.0%/pages +2.0%, allocations -2.9%; `pages-1000` pages/s +3.4%, allocations -1.2%; text/spans/PNG outputs byte-identical.
- **Canvas byte-normalization table reuse** (#1099): the 256-entry byte→f64 table is reused for remaining canvas group, coverage, compositing and clip-mask conversions (bit-identical values); measured release builds of 1.59.0 vs this branch over 2 alternating `corpus` pairs: `corpus.render_pages_s` medians 971.3 → 1017.0 (+4.7%); allocations unchanged, 26/26 corpus PNGs identical, fixtures within noise.

All performance entries preserve rendered output and pass `pdf2-bench --check` within tolerance.

## [1.59.0] — 2026-12-21

### Added

- **CLI annotation authoring** (#1087): new `add-link` (URI or GoTo destination with `/Fit`, `/FitH`, `/FitV`, `/FitR` or `/XYZ` view), `add-annotation` (`highlight`, `underline`, `strikeout`, `text`, `freetext`, `square`, `circle`, `line`, with rect, color, contents, title, subject and opacity options), `remove-annotation` (1-based annotation index) and `clear-annotations` (one page or `--all`), all writing incremental updates with documented defaults, `--json` output and usage/input exit codes. Adds `MutableDocument::add_link_annotation_with_view` for non-`/Fit` links with finite-coordinate validation; `add_link_annotation` delegates with `/Fit`.
- **Predefined vertical CMaps** (#1088): all shipped Japan1/GB1/CNS1/Korea1 predefined CMaps now resolve their Adobe `-V` aliases case-insensitively (44 added, `CNS-EUC-V` uses its own table; `83pv-RKSJ-V` is refused like Adobe's resources), sharing horizontal code-to-text tables where Adobe's vertical CMaps inherit them. Vertical writing mode propagates through `EncodingCMap` `usecmap` bases and direct predefined `/Encoding` names, so `/W2`/`/DW2` advances, code splitting and vertical column extraction work for predefined and embedded CMaps.
- **PDF 2.0 metadata authoring** (#1086): `MutableDocument::set_page_measurement`/`clear_page_measurement` write or clear rectilinear `/Measure` dictionaries; `set_page_geospatial`/`clear_page_geospatial` write the full modeled `/GEO` dictionary (`/Bounds`, `/GCS`, `/DCS`, `/PDU`, `/GPTS`, `/LPTS`, `/PCSM`) while preserving rectilinear and annotation measures; `set_requirements`/`clear_requirements` write or clear catalog `/Requirements`; `set_page_piece`/`clear_page_piece_info` update one `/PieceInfo` application entry. All validate names, finite values, array shapes and 4096-entry/value ceilings before mutating.
- **Wasm authoring parity** (#1089): new bindings for highlight/underline/strikeout/text/free-text/square/circle/line annotations and `flattenPageAnnotations`, plus `attachFileWithRelationship`, `attachFileToPage`, `updateAttachment` and `removePageAttachment`; `appendPageContent`, `prependPageContent` and `replacePageContent` accept strings or `Uint8Array`. JS-boundary argument validation keeps the receiver immutable and returns incrementally updated PDF bytes. Wasm gzip budgets step to 920/1064 KiB with CI-runner measurements recorded in `docs/PERFORMANCE.md`.

## [1.58.0] — 2026-12-21

### Added

- **Optional-content layer selection when rendering** (#1082): new `pdf2_render::OptionalContentOverride` (`new`, `show_group`, `hide_group`, `show_name`, `hide_name`) with ordered last-match-wins rules and unspecified groups inheriting the document default `/D`; new `render_page_with_override` and `render_page_number_with_override`. Effective visibility applies to marked-content `/OC`, `/OC` arrays and `/OCMD` membership policies (`AnyOn`, `AllOn`, `AnyOff`, `AllOff`), Form/image XObject and annotation `/OC`, and child transparency/soft-mask walkers; direct OCG dictionaries can match by name, dangling references stay visible, and every existing render entry point is byte-identical.
- **Embedded-file authoring completion** (#1083): `MutableDocument` now exposes `attach_file_with_relationship`, `attach_file_to_page`, `update_attachment`, `remove_page_attachment` and `remove_attachment` alongside `attach_file`. A bounded `/EmbeddedFiles` name-tree writer handles `/Filespec` streams with `/UF`, `/F`, `/Desc` and `/AFRelationship`, catalog/page `/AF` associations, in-place updates preserving the Filespec id, and removals pruning empty tree/`/Names`/`/AF` entries; refusals cover invalid names, duplicates, malformed trees/arrays, bad/direct pages and 4096-entry ceilings.
- **CLI editing commands** (#1081): new `pdf2 set-outlines <file> --outlines <json-file> --out <path> [--password] [--json]` replaces or clears `/Outlines` from nested JSON (`title`, 1-based `destination` page and view, `open`/`bold`/`italic`, `children`) with strict validation and no partial output on refusal; documents the full existing editing command suite (`fill`, `set-button`, `attach`, `set-metadata`, `set-metadata-fields`, `set-box`, `rotate`, `set-default`, `set-field-flag`, `set-page-labels`, `set-info`, `add-page`, `remove-page`).

### Performance

- **Specialized bilinear shading painter** (#1084): a dedicated axis-aligned 2×2 sampled shading path keeps two x-interpolated table rows per column in a plain `[[f64; 4]; 2]` and monomorphizes opaque fast row loops over output count, direct colour space and unclamped `[0,1]` range, preserving exact arithmetic order and reusing existing evaluation/conversion for coverage/blend paths. Measured on macOS arm64 M3 (`pdf2-bench --runs 10`, paired alternating release builds, 3 pairs, medians): corpus 29.597 → 28.221 ms (-4.65%), corpus render pages/s 912.3 → 956.7 (+4.88%), fixtures 18.422 → 18.294 ms (-0.69%), objects-65000 3.792 → 3.730 ms; allocations/bytes identical; `function_based_shading_cmyk.pdf` 500 renders 3.87 → 3.33 s user (-14%); renderer golden/shading tests and `pdf2-bench --check` pass.

## [1.57.2] — 2026-12-21

### Fixed

- **Vertical composite-font text extraction** (#1071): `Document::extract_text`, `spans`, `search` and `search_matches` now read Type0 `/WMode 1` fonts instead of refusing them. Writing mode is detected from `/Identity-V`, shipped vertical predefined CMaps, embedded `/WMode 1` or vertical `usecmap`, and descendant CIDFont `/WMode 1`; codes split through the CMap code space and decode via `/ToUnicode`, predefined or embedded tables. Pen advances down columns using `/DW2` (default `[880 -1000]`) and `/W2` metrics, `Tc`/`Tw` per 9.4.4 without `Tz`, vertical `TJ` adjustments, gap spaces, `rise` and transforms; vertical columns, per-character vertical advances and column-width spans/search boxes follow the same geometry. Malformed `/DW2`/`/W2`/`/WMode` return named `Error::Malformed`; unshipped vertical CMaps remain refused. Horizontal extraction is unchanged and `/Identity-H` with descendant `/WMode 1` now matches the renderer.
- **Form filling and flattening correctness** (#1072): `set_text`/`set_button` now refuse read-only fields like `set_choice`; switching a button clears stale `/AS` on sibling state-bearing widgets so radio groups have one selected widget; shared field dictionaries with `/Kids` widget arrays stay one field owning `/V`/`/DV`/`/I`/flags and are found by direct lookup too; `set_text` on a choice field updates/removes stale `/I`, and inherited `/V` arrays read back through `choice_values`; generated appearances mask password characters with `*`, preserve non-size `/DA` operators for auto-size and strip CR from CRLF multiline values; flattening prunes terminal fields whose `/Widget` points at a flattened widget and records resolved annotation ids for indirect chains.
- **Annotation optional-content visibility** (#1076): annotation dictionary `/OC` is honoured before drawing `/Annots → /AP → /N` (ISO 32000-2 12.5.2 Table 164): hidden OCG membership, OCMD membership, arrays and dangling-reference fallback follow the document default configuration, so hidden annotations are skipped as if absent.

### Security

- **ToUnicode `bfrange` overflow** (#1066): inclusive domain spans are computed in `u64` and array-form tracking uses a `u64` counter, preventing the `u32` overflow/panic on `<00000000>..<FFFFFFFF>` that wrapped the mapping count and bypassed `MAX_MAPPINGS`; valid single-code ranges ending at `0xFFFFFFFF` extract normally.
- **Filter and DecodeParms array caps** (#1074): all stream-decoding paths check `/Filter` and `/DecodeParms` array length against `MAX_FILTER_CHAIN` (64) before resolving entries, check indirectly named arrays before cloning, and do not descend into nested arrays. Crafted repeated-reference or nested arrays now fail with `Error::TooMany` before cloning large objects; unused `/DecodeParms` on filterless streams is not walked.
- **ImageMask decoded budget** (#1073): `/ImageMask` declared width × height is checked with `checked_mul` against `Document::decoded_limit()` before reading or widening packed bits, closing a path where a tiny 1-bit payload could expand to gigabytes while bypassing the documented 256 MiB budget.

### Performance

- **Bilinear sampled shading rows** (#1077): `Sampled2` precomputes x-interpolated table rows once per column and combines the two rows along y per pixel for bilinear 2×2 tables; other tables keep `eval_prepared`. Measured on macOS arm64 M3 (`pdf2-bench --runs 10`, paired alternating release runs, 4 pairs, medians): corpus 33.736 → 31.552 ms (-6.5%), `function_based_shading_cmyk.pdf` solo 9.647 → 7.784 ms (-19.3%); fixtures/pages/stream within noise; allocations identical and all 106 rendered corpus+fixture PNGs SHA-256 identical.
- **Glyph contour reuse and raster span fast paths** (#1078): a per-Walker scratch buffer reuses glyph contour storage, scanline conversion fast-paths 1/2 crossings, full-canvas clips skip per-pixel mask reads, interior span coverage accumulates vectorisably, and normal blending uses a 256-entry byte-to-float table with bit-identical values. Measured on macOS arm64 M3 (`pdf2-bench --runs 10`, paired alternating release runs, 5 pairs, medians): corpus 34.570 → 32.295 ms (-6.6%), fixtures 21.707 → 18.765 ms (-13.5%), `pages-1000` 31.663 → 30.607 ms (-3.3%), stream within noise; allocations identical and pixel hashes identical for all 82 fixture pages at 1×/2× and 27 corpus pages.
- **Parser integer, token and page-resource fast paths** (#1079): plain decimal integers lex through a direct `i64` path (including `i64::MIN`), the parser replaces its heap `VecDeque<Token>` with an inline two-token buffer and avoids `"R".to_vec()` per indirect reference, and page `/Resources` is taken by value and resolved once. Measured on macOS arm64 M3 (`pdf2-bench --runs 10`, paired alternating release runs, 4 pairs, medians): `pages-100` 390 177 → 444 872 pages/s (+14.0%), `pages-1000` 397 339 → 445 641 (+12.2%), fixtures +9.5%, `read_mb_s` +5.5–13.9%; allocations fall 15.2–15.3% on pages groups and 13.6% on fixtures, alloc bytes -6.5%/-7.8%; all corpus PNGs and text/spans/glyphs/page-content outputs byte-identical.

All performance entries preserve existing rendered output and pass `pdf2-bench --check` within tolerance. Wasm smoke budgets step to 252/260 KiB and npm/demo size budgets to 876/1016 KiB, with the runner measurements recorded in `crates/pdf2-wasm-smoke/smoke.mjs` and `crates/pdf2-wasm/check.mjs`.

## [1.57.1] — 2026-12-21

### Performance

- **Canonical classic xref row fast path** (#1068): `parse_table` reads canonical 20-byte `xref` rows (10 offset digits, 5 generation digits, `n`/`f`, two separator bytes) directly, falling back to the generic parser for any non-canonical or malformed row. Measured on macOS arm64 M3 (`pdf2-bench --runs 10`, 3 paired alternating release runs, medians): `objects-65000` pages/s 185.53 → 256.99 (+38.5%), read 717.78 → 975.13 MB/s (+35.9%), text 199.78 → 276.82 pages/s (+38.6%), render 198.70 → 264.67 pages/s (+33.2%); `pages-1` +17.3%, `pages-1000` +10.9%; allocations and alloc bytes identical in every group, all 27 corpus PNGs and text/spans outputs byte-identical.
- **Sampled shaded-row fast path** (#1067): axis-aligned shading precomputes only the contiguous valid column span, writes opaque full-coverage rows directly into the canvas row buffer in 4-byte chunks, converts sampled outputs through a fixed `[f64; 4]` path, and unrolls `Sampled2::eval_prepared` corners preserving exact f64 operation order. Measured on macOS arm64 M3 (`pdf2-bench --runs 10`, 6 paired alternating release runs, medians): corpus 40.312 → 34.999 ms (-13.2%), `function_based_shading_cmyk.pdf` solo 17.92 → 11.52 ms (-35.7%); fixtures/pages/stream unchanged within noise; allocations identical and all 27 corpus PNGs SHA-256 identical.
- **Streamlined raster fill blending** (#1069): the scan converter copies each edge locally before the 4-subrow loop so field loads hoist, converts fill-colour bytes to floats once per fill, and uses a bounds-hoisted opaque normal-blend path in the new `canvas/blend.rs` preserving source-over arithmetic. Measured on macOS arm64 M3 (`pdf2-bench --runs 10`, 2 paired alternating release runs, medians): corpus 40.37 → 38.72 ms (-4.1%), fixtures 21.09 → 19.85 ms (-5.9%), `pages-1000` 34.01 → 29.95 ms (-11.9%), `stream-1mb` 2.141 → 2.101 ms (-1.9%); allocations identical and all 190 successful renders across 620 tier-a files and 47 fixtures SHA-256 identical.

All performance entries preserve existing rendered output and pass `pdf2-bench --check` within tolerance. Wasm size budgets step to 872/1008 KiB with the CI runner measurement recorded in `crates/pdf2-wasm/check.mjs`.

## [1.57.0] — 2026-12-21

### Added

- **Optional content groups (layers)** (#1061): bounded `/OCProperties` reader exposes `OptionalContent`, `OptionalContentGroup`, `OptionalContentBaseState`, `Document::optional_content()` and `optional_content_groups()` with `/OCGs`, `/D` (`/BaseState` ON/OFF/Unchanged, `/ON`, `/OFF`), `/AS`→`/Configs`, names/intents and default visibility, with cycle/depth/4096-entry bounds and malformed refusals. Rendering honors the document default configuration: marked-content `/OC` (inline dictionaries, `/Resources /Properties` names, direct OCG/OCMD dictionaries, arrays, indirect refs), nested marked content, Artifact/ActualText/`q`/`Q` balance and Form/image XObject `/OC` skip hidden layers while leaving missing references visible. New `optional-content.pdf` fixture and renderer/read tests; no per-layer override parameter.
- **Choice fields and generated form appearances** (#1060): `MutableDocument::set_choice` fills combo/list choice fields (`/V` string or array, `/I` ascending option indices, multi-select validation, read-only refusal) and `regenerate_form_appearances` rebuilds `/AP /N` Form XObjects for text/choice fields from `/DA` (Helvetica 12 fallback), `/Rect`, `/Q`, multiline/comb wrapping, `/MK` background/border and PDF string escaping; `set_text` refreshes attributes and regenerates its appearance. New `Field::choice_values`, `Field::is_combo` and `Field::selected_indices`; `FieldValue` remains exhaustive and semver-stable.
- **Navigation authoring** (#1059): `OutlineEntry`, `OutlineDestination`, `DestinationView`, `MutableDocument::set_outlines` / `clear_outlines` write the catalog `/Outlines` tree (`/First`/`/Last`/`/Count`/`/Next`/`/Prev`/`/Parent`/`/F`/`/Dest`) with page/view/depth bounds; generic `set_open_action(&LinkAction)` handles explicit destinations and URIs; existing viewer-preference and open-action authoring paths gain validation. Round-trip tests cover incremental save and reopen.
- **AES-256 encryption on write** (#1062): `DocumentBuilder::encrypt(user_password, owner_password, permissions)` writes the `/V 5 /R 6` standard security handler (`/U`, `/O`, `/UE`, `/OE`, `/Perms`, `/Encrypt`), encrypts strings/streams and object-stream payloads, keeps the `/Encrypt` object and xref `/ID` clear, and fixes reading objects inside decrypted `/ObjStm`. Salts/file key/IVs are derived deterministically from the plaintext fingerprint and Algorithm 2.B because the crate has no RNG dependency and keeps `no_std`; saving the same document with the same passwords/permissions is byte-identical (documented publicly). New tests cover passwords, permissions, tamper refusal, raw no-plaintext and external `mutool`/`pdftotext` opens.

### Performance

- **Fast-path function shadings and full-mask fills** (#1063): `ClipMask` tracks all-255 coverage; opaque full-mask fills use a chunked whole-canvas write path and partial-mask blends reuse the converted byte colour; Type-1 functions get a dedicated shading path with precomputed axis-aligned columns and per-row/column `/Domain` checks, and `MAX_STEPS` is checked once at compile time. Measured on macOS arm64 M3 (`pdf2-bench --runs 10`, paired alternating release runs, 3 pairs, medians): corpus 52.839 → 42.494 ms (-19.6%), fixtures 23.650 → 22.362 ms (-5.5%); `axial_shading_many_inputs.pdf` 8.16 → 0.50 ms, `function_based_shading.pdf` 8.64 → 6.06 ms; allocations identical and all 27 corpus PNGs SHA-256 identical.
- **Pooled canvas buffers and dirty-row tracking** (#1064): a bounded per-thread pool reuses canvas buffers keyed by dimensions/background, restores only dirty rows, and `is_blank` scans only dirty rows; hot raster/image/mesh/shading loops mark rows once and use untouched pixel writers. Measured on macOS arm64 M3 (`pdf2-bench --runs 10`, paired alternating release runs, 3 runs, medians): `pages-1000` 72.32 → 34.17 ms (-52.8%), fixtures 21.57 → 20.94 ms (-2.9%), stream 2.17 → 2.15 ms; corpus 39.50 → 40.18 ms (+1.7%, within run noise); allocations identical and all 26 tier-a page-1 PNGs SHA-256 identical.

All performance entries preserve existing rendered output and pass `pdf2-bench --check` within tolerance. Wasm size budgets step to 864/1000 KiB with runner measurements recorded in `crates/pdf2-wasm/check.mjs` for this feature batch.

## [1.56.2] — 2026-12-20

### Fixed

- **Curve shorthand `v` and `y`** (#1046): `v` and `y` are cubic Bézier shorthands (ISO 32000-2 8.5.2.3); they were drawn as straight lines, collapsing closed shapes to zero area. `v` now uses the current point as its first control point and `y` the endpoint as its second; regression test confirms both shapes fill.
- **Simple-font word spaces from widths** (#1047): simple fonts with real `/Widths` or `/MissingWidth` advances now track the pen, so positioned `Tj` runs separated by a visible gap extract a space and span/search rectangles stay consistent; the documented no-widths fallback is preserved.
- **Text spacing state in extraction geometry** (#1048): `Tc`, `Tw`, `Tz` and `Ts` are parsed and saved/restored with `q`/`Q`, and applied to simple/composite glyph advances, `TJ` adjustments, quote operators and span/search boxes, matching the renderer’s 9.3.3/9.4.4 semantics; embedded-CMap extraction uses the same advance API.

### Security

- **RunLengthDecode output budget** (#1049): the remaining decoded-stream limit is checked with `checked_add` before every literal/repeat append, returning `Error::Limit` before growing past budget; exact-limit streams still decode and malformed truncation behavior is unchanged.
- **Type 5 mesh bounds** (#1050): `VerticesPerRow` and total decoded/padded vertices are capped with checked arithmetic immediately after parsing, and short-row padding is validated before resize so a tiny stream cannot clone arbitrary vertices.
- **Recursive colour-space alternates** (#1051): `MAX_SPACE_DEPTH = 32` bounds nested `Separation`, `DeviceN`, `ICCBased` and `Indexed` alternates in both parsing and image colour-space conversion, refusing self-referential or over-deep chains before stack overflow.

### Performance

- **Vectorized sampled shading accumulation** (#1056): sampled function output ranges are stored inline and `eval_prepared` accumulates into a fixed register array with a single output write, marked `#[inline(always)]` so row-table constants hoist; unit-range metadata skips redundant clamping when convex combinations cannot change converted bytes. Measured on macOS arm64 M3 (`pdf2-bench --runs 10`, paired alternating runs, medians): tier-a corpus 66.37 → 49.58 ms (-25.3%), tier-a total 197.30 → 181.78 ms (-7.9%), `function_based_shading_cmyk.pdf` solo 33.30 → 17.64 ms (-47.0%); allocations unchanged.
- **Hoist and cull long text runs** (#1057): the invariant linear part of `scale * text_matrix * ctm` is computed once per run, the last glyph `Rc` is reused without cloning, bounds work is skipped for empty glyphs, and a conservative suffix cull skips placement when every remaining glyph is provably off-canvas and the pen advances monotonically away while still updating the text matrix exactly. Measured on macOS arm64 M3 (3 paired alternating runs × 10 runs, medians): `stream-1mb` 12.286 → 2.350 ms (-80.9%), tier-a corpus 69.59 → 67.69 ms (-2.7%), fixtures 22.60 → 22.07 ms (-2.3%); allocations unchanged.
- **Shared loaded font state** (#1055): loaded font programs, width vectors, CID/Type3/kern state are held behind `Rc`, and text strings/font names are borrowed at `/Tf`, `Tj`, `'`, `"` and `TJ`; measured on macOS arm64 M3 (4 alternating samples × 10 runs): tier-a corpus 411.21 → 415.13 pages/s (+0.95%), stream-1mb 88.00 → 88.32 pages/s (+0.36%), pages-1000 13 877 → 13 897 pages/s (+0.14%), fixtures -0.05%; allocations unchanged.

All correctness, security and performance entries have regression tests or byte-identical rendered output comparisons; all 27 corpus PNGs remain SHA-256 identical and `pdf2-bench --check` passes within tolerance.

## [1.56.1] — 2026-12-20

### Performance

- **Byte-level classic xref parsing** (#1052): a direct parser for classic `xref` tables avoids 65k `Lexer`/`Parser` token and `BTreeMap` builds, with fallback to the token parser on non-conforming syntax; measured on macOS arm64 M3 (`pdf2-bench`, 5 alternating samples × 10 runs): `objects-65000.render_pages_s` 83.04 → 185.94 pages/s (+123.9%), `objects-65000.read_mb_s` 301.20 → 722.55 MB/s (+139.9%), allocations 86 764 → 10 924 (-87.4%), alloc bytes 9 154 706 → 6 427 922 (-29.8%); corpus and pages-1000 allocations fall slightly and output is unchanged.
- **Reuse glyph advances and update text translation in place** (#1045): the simple-text loop uses the glyph already fetched for placement for its advance instead of a second encoding/cmap/glyph-cache lookup, and updates only the text matrix translation for advances/adjustments; measured on macOS arm64 M3 (`pdf2-bench`, 4 process samples × 10 runs): `stream-1mb` render 56.61 → 87.47 pages/s (17.66 → 11.43 ms, -35.3%), other groups unchanged within noise.
- **Precompute sampled shading axes and mesh geometry** (#1053): axis-aligned function shadings precompute per-column/per-row inverse samples and evaluate through `Sampled2::eval_prepared`; `Separation`/`DeviceN` tint evaluation reuses `ColorScratch`; mesh painting precomputes device triangles/areas and reuses interpolation/function/colour buffers. Measured on macOS arm64 M3 (`pdf2-bench`, 10 runs): corpus 80.99 → 66.55 ms (-17.8%), fixtures 26.78 → 21.67 ms (-19.1%), total 231.09 → 211.60 ms (-8.4%); `function_based_shading_cmyk.pdf` 45.79 → 32.06 ms (-29.5%), `mesh-shading.pdf` 7.62 → 3.62 ms (-52.6%), `separation.pdf` 3.18 → 2.29 ms (-27.4%); all 27 corpus PNG comparisons SHA-256 identical and allocation counts unchanged.

All performance entries preserve existing rendered output; `pdf2-bench --check` passes within tolerance and README corpus history is updated for this release.

## [1.56.0] — 2026-12-20

### Added

- **Annotation authoring and flattening** (#1038): highlight, underline and strikeout markup annotations with `/QuadPoints`; sticky-note `/Text`, `/FreeText`, square, circle and line annotations with generated `/AP /N` Form XObject appearances; `set_page_annotation_color`; `flatten_page_annotations` and `flatten_all_annotations` append visible appearances to page `/Contents` using the renderer’s placement, preserve resources, and prune flattened leaf widgets from `/AcroForm`.
- **Embedded CMap composite fonts** (#1040): public bounded `pdf2::EncodingCMap` parsing `begincodespacerange`, `begincidrange`, `begincidchar`, `usecmap` (Identity and shipped predefined bases) and `/WMode`; text extraction splits embedded-CMap codes by code space and maps text through `/ToUnicode` or a predefined base; the renderer draws embedded-CMap Type 0 fonts with CID widths, `/CIDToGIDMap` and horizontal/vertical writing.
- **Structured XMP editing and PDF/A checks** (#1041): `MetadataFields`, `MutableDocument::set_metadata_fields`, and CLI `set-metadata-fields` (merge-preserving, `--json`, passwords) with XML escaping and PDF/A identification carry-over; new PDF/A findings for output-intent profile `/N`/ICC consistency, PDF/A-4 embedded fonts, PDF/A-1b embedded-file prohibition, and PDF/A-1b `/Info`↔XMP synchronization.
- **Inline images** (#1043): render `BI`/`ID`/`EI` images through the normal image path with abridged dictionary parsing, bounded `EI` detection and JPEG-EOI validation; supports DeviceGray/RGB/CMYK/Indexed, 1/2/4/8/16-bit, `/Decode`, masks, `/Interpolate`, CTM and all existing filter chains; unsupported inline filters are reported as `BI:filter`.

### Performance

- **Shared all-visible clip masks** (#1037): one copy-on-write all-1024 mask per canvas size instead of allocating and filling 484 KiB per page; measured on macOS arm64 M3 with `pdf2-bench` (3 process samples × 10 runs): pages-1000 12 303.56 → 13 631.38 pages/s (81.3 → 73.4 ms, -9.7%), pages-200 15.58 → 14.07 ms (-9.7%), pages-100 7.76 → 6.97 ms (-10.2%); output unchanged.
- **Direct-byte function shading fast path** (#1039): direct Gray/RGB/CMYK byte conversion, opaque Normal pixel writes, axis-aligned inverse hoisting and fixed-buffer two-axis sampled evaluation; measured on macOS arm64 M3 with `pdf2-bench` (10 runs): tier-a report total 273.8688 → 253.3681 ms (-7.5%), corpus group 114.5170 → 82.4471 ms (-28.0%), `function_based_shading_cmyk.pdf` solo 80.1908 → 45.7070 ms (-43.0%); all 27 corpus PNG comparisons SHA-256 identical and allocation counts unchanged.

Wasm budgets moved to 848 KiB npm / 984 KiB demo and 242/253 KiB smoke for the embedded-CMap parser and shading fast path, with runner measurements recorded in `docs/PERFORMANCE.md`.

## [1.55.2] — 2026-12-20

### Performance

- Two-axis sampled `/FunctionType 0` functions bypass the eight-entry active-axis scratch array and repeated `/Encode`/`/Domain` lookups when `/Encode` is absent: `function_based_shading_cmyk.pdf` render-only 110.3 ms → 87.2 ms (-20.9%); corpus report total 317.7 ms → 295.2 ms (-7.1%), corpus group 145.3 ms → 123.6 ms (-14.9%) on macOS arm64 M3; all 26 corpus page-1 PNGs SHA-256 identical and `function_based_shading_cmyk.pdf` page 2 byte-identical (#1027).
- Uniform white canvases fill with one `vec![255; len]` memset instead of allocating zeroed memory and overwriting each pixel: `pages-1000` 88.5 ms → 79.6 ms (-10.1%), `pages-200` 17.2 ms → 15.4 ms (-10.5%), `pages-100` 8.5 ms → 7.6 ms (-10.6%); corpus report total 317.7 ms → 301.4 ms (-5.1%); all 26 corpus page-1 PNGs SHA-256 identical (#1028).
- Sampled-function corners accumulate in one contiguous pass over output values instead of looping outputs around corners: `function_based_shading_cmyk.pdf` 86.93 ms → 76.56 ms (-11.9%); corpus report total 285.1 ms → 272.5 ms (-4.4%), corpus group 124.0 ms → 113.1 ms (-8.8%); all 26 corpus page-1 PNGs SHA-256 identical and `function_based_shading_cmyk.pdf` page 2 byte-identical (#1029).

### Fixed

- `/ActualText` is decoded as a PDF text string (PDFDocEncoding or UTF-16BE), fixing UTF-16BE and PDFDocEncoding marked-content extraction (#1033).
- `BT` resets the text matrix and pen positions to identity, so a second text object using `Td`/`T*` no longer inherits the previous text object's translation (#1034).
- Two-axis sampled functions without `/Encode` scale inputs by the default `[0, Size-1]` encode range before clamping, fixing table positions for `Size > 2` (#1035).

### Security

- Type 1 `/Subrs` declared counts and `dup` indices are capped with checked slot arithmetic before resizing, preventing parse-time multi-gigabyte allocations (#1030).
- CID `/W` ranges are stored compactly and clamped to reachable two-byte CIDs, preventing a huge range from expanding into a multi-gigabyte `Vec` (#1031).
- `/ObjStm` `/N` is validated against the remaining object budget and header bytes before allocation, with incremental checks in both normal and recovery paths so repeated object numbers cannot bypass the ceiling (#1032).

Calibration tests pass; the performance entries keep rendered output byte-identical, and README render-time history is updated for this release.

## [1.55.1] — 2026-12-20

### Performance

- Reuse decoded small images within a page and add a direct-byte blend path: `blendmode.pdf` render-only 9.35 ms → 3.41 ms (-63.5%); corpus report total 383.9 ms → 379.5 ms (-1.1%), corpus group 208.8 ms → 205.5 ms (-1.6%) on macOS arm64 M3; all 26 corpus PNGs SHA-256 identical and fixture allocations unchanged (#1024).
- Function shadings paint only their transformed `/Domain` bounds; sampled `/FunctionType 0` tables decode once at parse time with a two-axis bilinear fast path; flat calculator programs run on a reusable `f64` stack: `function_based_shading.pdf` 14.32 ms → 9.08 ms (-36.6%), `function_based_shading_cmyk.pdf` 160.64 ms → 110.3 ms (-31.3%); corpus report total 383.9 ms → 325.7 ms (-15.2%), corpus group 208.8 ms → 149.3 ms (-28.5%); all 26 corpus page-1 PNGs SHA-256 identical and `function_based_shading_cmyk.pdf` page 2 byte-identical (#1025).

Calibration tests pass and measured output is unchanged; README render-time history is updated for this release.

## [1.55.0] — 2026-12-20

### Added

- Complete Unicode predefined-CMap coverage: `UniGB-UCS2-H`, `UniCNS-UCS2-H` and `UniKS-UCS2-H` behind the `gbk`, `cns` and `korean` features, generated by `cargo xtask cmaps`; the P2VR header is aligned so Unicode tables are read from the correct count/data offset. New extraction tests cover all three families (#1019).
- Complete annotation records: `AnnotationDetail` and `Document::page_annotation_details` return id, subtype, rect, contents, flags, title, subject, opacity, modification date, unique name, border width/dashes, colour and quad points in one model; wasm exposes `pageAnnotationDetails` (#1020).
- Complete form field metadata: `FormFieldMetadata` and `Document::form_field_metadata` expose tooltip (`/TU`), mapping name (`/TM`), rich-text value (`/RV`), default style (`/DS`) and max length alongside name/kind; wasm exposes `formFieldMetadata` (#1021).

### Performance

- Constant axial shadings use a direct opaque-mask canvas fill while preserving exact blending for partial coverage, alpha and blend modes: `axial_shading_many_inputs.pdf` 32.0 ms → 13.2 ms (-58.8%); corpus report total 403.0 ms → 383.9 ms (-4.7%), corpus group 227.0 ms → 208.8 ms (-8.0%) on macOS arm64 M3; all 26 corpus PNGs SHA-256 identical (#1022).

## [1.54.1] — 2026-12-20

### Fixed

- `/DeviceN` shading spaces now retain their colourant count instead of assuming one component (#1011).
- `/PatternType 2` shading patterns now combine their own `/Matrix` with the shading matrix and CTM (#1012).
- Null inherited page attributes (`/MediaBox`, `/CropBox`, `/Rotate`, `/Resources`) now inherit from the parent page-tree node in both page-tree walks (#1013).

### Security

- PostScript calculator programs are capped at 4096 tokens during parsing (#1014).
- Sampled `/FunctionType 0` streams decode only their declared `/Size` product times output count, capped at 2^24 samples (#1015).
- `/Function` parameter arrays (`/Domain`, `/Range`, `/Encode`, `/Decode`, `/C0`, `/C1`) are capped at 4096 entries before copying (#1016).

### Performance

- Shading functions no longer build and clamp a domain-sized input array per pixel: corpus render total 668.4 ms → 496.2 ms (-25.8%), corpus group 489.2 ms → 324.1 ms (-33.8%) on macOS arm64 M3; all 26 corpus PNGs byte-identical (#1008).
- Constant axial shadings paint one colour lookup instead of evaluating the function per pixel: `axial_shading_many_inputs.pdf` 124.0 ms → 32.2 ms (-74.0%); total 496.2 ms → 411.8 ms (-17.0%) (#1009).
- Reusable calculator scratch buffers: `function_based_shading.pdf` 46.2 ms → 35.2 ms (-24.0%); total 411.8 ms → 403.0 ms (-2.1%) (#1010).

## [1.54.0] — 2026-12-20

### Added

- `Document::form_field_values()` / wasm `formFieldValues()` — AcroForm field values as text (#996).
- `Document::form_field_default_values()` / wasm `formFieldDefaultValues()` — default values as text (#997).
- `Document::form_field_choice_names()` / wasm `formFieldChoiceNames()` — choice AcroForm field names (#998).
- `Document::form_field_signature_names()` / wasm `formFieldSignatureNames()` — signature AcroForm field names (#999).
- `Document::page_transition_style(index)` / wasm `pageTransitionStyle(index)` — `/Trans /S` style (#1000).
- `Document::page_transition_duration(index)` / wasm `pageTransitionDuration(index)` — `/Trans /D` duration (#1001).
- `Document::page_transition_dimension(index)` / wasm `pageTransitionDimension(index)` — `/Trans /Dm` dimension (#1002).
- `Document::page_transition_motion(index)` / wasm `pageTransitionMotion(index)` — `/Trans /M` motion (#1003).
- `Document::page_transition_direction(index)` / wasm `pageTransitionDirection(index)` — `/Trans /Di` direction (#1004).
- `Document::output_intent_destination_profiles()` / wasm `outputIntentDestinationProfiles()` — `/DestOutputProfile` ids (#1005).

### Performance

- Reserve the top-level AcroForm field count before walking the field list: `pdf2 forms /tmp/perf-forms.pdf`, macOS arm64 M3, 30 interleaved runs, median 12.15 ms → 12.04 ms (-0.9%); output unchanged (#1006).

Calibration tests pass and measured output is unchanged; README render-time history is updated for this release.

## [1.53.1] — 2026-12-20

### Fixed

- Treat null `/AcroForm /Fields` arrays (direct or indirect) as absent on traversal and lookup paths (#986).
- Treat null `/Annots` arrays (direct or indirect) as absent (#987).
- Treat an indirect reference from page `/Contents` to null as no content streams (#988).

### Security

- Reject PDF strings whose encoded bytes exceed twice `MAX_TEXT_BYTES` plus a UTF-16 BOM before decoding (#989).
- Apply the same encoded-byte precheck to catalog strings and viewer preference strings (#990).
- Cap widget `/AP /N` appearance state names at `MAX_TEXT_BYTES` (#991).

### Performance

- Stream `pdf2 pages --json` with direct string/box writers: 10 000 pages, macOS arm64 M3, 15 interleaved runs, median 29.30 ms → 21.77 ms (-25.7%), mean 29.54 ms → 21.81 ms; output SHA-256 unchanged (#992).
- Stream `pdf2 page-boxes --all --json` with direct number writers: 10 000 pages, median 31.35 ms → 23.37 ms (-25.4%), mean 34.47 ms → 27.50 ms; output SHA-256 unchanged (#993).
- Stream `pdf2 page-units --json` with direct number writers: 10 000 pages, median 21.35 ms → 20.30 ms (-4.9%), mean 21.47 ms → 20.31 ms; output SHA-256 unchanged (#994).

Calibration tests pass and measured output is unchanged; README render-time history is updated for this release.

## [1.53.0] — 2026-12-20

### Added

- `Document::output_intent_conditions()` / wasm `outputIntentConditions()` — `/OutputCondition` strings (#974).
- `Document::output_intent_registry_names()` / wasm `outputIntentRegistryNames()` — `/RegistryName` strings (#975).
- `Document::output_intent_infos()` / wasm `outputIntentInfos()` — `/Info` strings (#976).
- `Document::requirement_types()` / wasm `requirementTypes()` — `/Requirements` `/Type` names (#977).
- `Document::requirement_infos()` / wasm `requirementInfos()` — `/Requirements` `/Info` descriptions (#978).
- `Document::form_field_required_names()` / wasm `formFieldRequiredNames()` — required AcroForm fields (#979).
- `Document::form_field_multiline_names()` / wasm `formFieldMultilineNames()` — multiline AcroForm fields (#980).
- `Document::form_field_password_names()` / wasm `formFieldPasswordNames()` — password AcroForm fields (#981).
- `Document::embedded_file_count()` / wasm `embeddedFileCount()` — embedded file count (#982).
- `Document::associated_file_count()` / wasm `associatedFileCount()` — associated file count (#983).

### Performance

- Write annotation rectangle JSON numbers directly with `json::write_numbers`, avoiding a temporary numbers string per annotation: `pdf2 annotations /tmp/perf-forms.pdf --json` (384 KB output), macOS arm64 M3, 20 interleaved runs, median 10.73 ms → 10.19 ms (-5.0%), mean 10.82 ms → 10.29 ms; output SHA-256 unchanged (#984).

Calibration tests pass and measured output is unchanged; README render-time history is updated for this release.

## [1.52.1] — 2026-12-20

### Fixed

- Treat a null trailer `/Encrypt` value as unencrypted instead of refusing the document (#964).
- Treat direct or indirect null `/PieceInfo` as absent in page piece reads (#965).
- Treat direct or indirect null `/DParts` arrays as absent in document part reads (#966).

### Security

- Cap `/EmbeddedFiles` name-tree keys during attachment edits at `MAX_TEXT_BYTES` (#967).
- Cap `/Opt` export and display strings during choice appearance lookup (#968).
- Bound `/EmbeddedFiles` `/Names` arrays before editing and borrow direct arrays (#969).

### Performance

- Write glyph JSON text directly with `json::write_string`, avoiding one temporary string per glyph: `pdf2 glyphs /tmp/perf-text.pdf --all --json` (141 500 glyphs), macOS arm64 M3, 15 interleaved runs, median 179.88 ms → 177.56 ms (-1.3%); output SHA-256 unchanged (#970).
- Stream form JSON with direct string writers: `pdf2 forms /tmp/perf-forms.pdf --json`, 20 interleaved runs, median 12.70 ms → 12.31 ms (-3.1%); output SHA-256 unchanged (#971).
- Stream annotation JSON with direct string writers: `pdf2 annotations /tmp/perf-forms.pdf --json`, 20 interleaved runs, median 11.58 ms → 11.38 ms (-1.7%); output SHA-256 unchanged (#972).

Calibration tests pass and measured output is unchanged; README render-time history is updated for this release.

## [1.52.0] — 2026-12-20

### Added

- `Document::extension_levels()` / wasm `extensionLevels()` — `/ExtensionLevel` per extension (#950).
- `Document::output_intent_identifiers()` / wasm `outputIntentIdentifiers()` — `/OutputConditionIdentifier` values (#951).
- `Document::requirement_versions()` / wasm `requirementVersions()` — `/Requirements` version strings (#952).
- `Document::page_annotation_titles(index)` / wasm `pageAnnotationTitles(index)` — annotation `/T` titles (#953).
- `Document::page_annotation_subjects(index)` / wasm `pageAnnotationSubjects(index)` — annotation `/Subj` subjects (#954).
- `Document::page_annotation_opacities(index)` / wasm `pageAnnotationOpacities(index)` — annotation `/CA` opacities, defaulting to 1.0 (#955).
- `Document::page_annotation_dates(index)` / wasm `pageAnnotationDates(index)` — parsed annotation `/M` dates (#956).
- `Document::page_piece_dates(index)` / wasm `pagePieceDates(index)` — `/PieceInfo` `/LastModified` dates (#957).
- `Document::named_destination_kinds()` / wasm `namedDestinationKinds()` — destination kind names (#958).
- `Document::form_field_kinds()` / wasm `formFieldKinds()` — AcroForm `/FT` type names (#959).
- `Document::form_field_quaddings()` / wasm `formFieldQuaddings()` — AcroForm `/Q` quadding values (#960).
- `Document::form_field_default_appearances()` / wasm `formFieldDefaultAppearances()` — AcroForm `/DA` default appearance strings (#961).

### Performance

- Stream `pdf2 glyphs --json` directly to buffered stdout instead of building per-page and per-glyph strings and joining them: 141 500 glyphs on macOS arm64 M3, 20 interleaved runs, median 188.91 ms → 182.49 ms (-3.4%), mean 196.89 ms → 188.69 ms; output SHA-256 unchanged (#962).

Calibration tests pass and measured output is unchanged; README render-time history is updated for this release.

## [1.51.1] — 2026-12-20

### Fixed

- Treat null `/Names` and `/EmbeddedFiles` entries as absent in `Document::embedded_files()` (#939).
- Treat a null `/AcroForm` as absent so form readers report no fields (#940).
- Treat a null `/DPartRoot` as absent in `Document::document_parts()` (#941).

### Security

- Cap form default-appearance (`/DA`) strings on the direct lookup path (#942).
- Cap `/PieceInfo` `/LastModified` date strings before parsing (#943).
- Cap string-based `/OpenAction` destination names (#944).

### Performance

- Buffer `pdf2 extensions` output: 4096-entry workload on macOS arm64 M3, 15 runs after 3 warmups: median 25.76 ms → 23.90 ms (-7.2%); output SHA-256 unchanged (#945).
- Preallocate and unstable-sort extension entries: same workload, 25.91 ms → 25.77 ms (-0.5%) (#946).
- Avoid cloning inline `/Extensions` dictionaries: same workload, 25.72 ms → 25.42 ms (-1.2%) (#947).

Calibration tests pass and measured output is unchanged; README render-time history is updated for this release.

## [1.51.0] — 2026-12-20

### Added

- `Document::outline_bold_flags()` / wasm `outlineBoldFlags()` — outline bold flags in depth-first order (#926).
- `Document::outline_italic_flags()` / wasm `outlineItalicFlags()` — outline italic flags in depth-first order (#927).
- `Document::outline_leaf_count()` / wasm `outlineLeafCount()` — outline items without children (#928).
- `Document::named_destination_count()` / wasm `namedDestinationCount()` — named destination count (#929).
- `Document::document_catalog_version()` / wasm `documentCatalogVersion()` — catalog `/Version` override (#930).
- `Document::extension_base_versions()` / wasm `extensionBaseVersions()` — `/BaseVersion` per extension (#931).
- `Document::output_intent_count()` / wasm `outputIntentCount()` — output intent count (#932).
- `Document::requirement_count()` / wasm `requirementCount()` — requirements count (#933).
- `Document::page_measurement_count(index)` / wasm `pageMeasurementCount(index)` — measurement count from page and annotations (#934).
- `Document::document_part_leaf_flags()` / wasm `documentPartLeafFlags()` — childless document part flags (#935).
- Render-time graphs use a high-contrast dark line palette, Mermaid data labels, per-point SVG values and finer grid ticks (#936).

### Performance

- Buffer `pdf2 pieces` output, preallocate piece entries and use `sort_unstable_by` (#937): 4096-entry workload on macOS arm64 M3, 15 runs after 3 warmups: median 29.44 ms → 26.88 ms (-8.7%); output SHA-256 unchanged.

Calibration tests pass and measured output is unchanged; README render-time history is updated for this release.

## [1.50.1] — 2026-12-20

### Fixed

- Treat null `/Requirements`, `/OutputIntents` and `/AF` catalog entries (direct or indirect) as absent instead of malformed (#923).

### Security

- Cap untrusted annotation subtype names, extracted XMP metadata fields and lookup-path form field names at `MAX_TEXT_BYTES` (#924).

### Performance

- Skip glyph box collection for untraced renders: corpus render report 668.2 ms → 646.4 ms (-3.3%); `stream-1mb` 28.0 ms → 23.7 ms (-15.4%) on macOS arm64 (#921).
- Skip untraced character lookup and cache the last glyph lookup in text runs: `stream-1mb` 23.7 ms → 17.6 ms (-25.8%) (#922).

Calibration tests pass and measured output is unchanged; README render-time history is updated for this release.

## [1.50.0] — 2026-12-20

### Added

- `Document::page_annotation_ids()` / wasm `pageAnnotationIds()` — annotation object ids, null for inline entries (#910).
- `Document::page_link_other_count()` / wasm `pageLinkOtherCount()` — non-URI/GoTo link action count (#911).
- `Document::extension_developers()` / wasm `extensionDevelopers()` — catalog `/Extensions` developer prefixes (#912).
- `Document::requirement_subtypes()` / wasm `requirementSubtypes()` — `/Requirements` subtype names (#913).
- `Document::output_intent_subtypes()` / wasm `outputIntentSubtypes()` — `/OutputIntents` subtype names (#914).
- `Document::page_measurement_scale_ratios()` / wasm `pageMeasurementScaleRatios()` — `/Measure` scale-ratio strings (#915).
- `Document::page_piece_private_types()` / wasm `pagePiecePrivateTypes()` — `/PieceInfo` `/Private` kinds (#916).
- `Document::document_part_ids()` / wasm `documentPartIds()` — PDF 2.0 document part object ids (#917).
- `Document::page_geospatial_pdu()` / wasm `pageGeospatialPdu()` — preferred display units of geospatial measures (#918).
- `Document::outline_open_flags()` / wasm `outlineOpenFlags()` — outline open flags in depth-first order (#919).

### Performance

- Cache glyph-local bounds across repeated text codes and transform the box corners instead of every contour point: corpus render report 966.8 ms → 653.4 ms (-32.4%); `stream-1mb` 348.1 ms → 28.4 ms (-91.9%) on macOS arm64 (#909).

Calibration tests pass and measured output is unchanged; README render-time history is updated for this release.

## [1.49.1] — 2026-12-19

### Performance

- Buffer `pdf2 geospatial` output: 1,000-page geospatial PDF, median 8.73 ms → 6.88 ms (-21.2%; #898).
- Buffer `pdf2 glyphs` output: 4.5 MB / 141,500-line fixture, median 246.13 ms → 180.79 ms (-26.5%; #899).
- Buffer `pdf2 text` output: 999-line fixture, median 6.16 ms → 5.42 ms (-12.0%; #900).

### Fixed

- Treat direct or indirect catalog `/Metadata null` as absent in `metadata_fields()` and `metadata()` (#901).
- Treat direct or indirect catalog `/ViewerPreferences null` as absent (#902).
- Treat direct or indirect catalog `/Extensions null` as an empty extension list (#903).

### Security

- Cap AcroForm field `/T` names, `/V` and `/DV` values, and `/DA` appearances at 4096 bytes (#904).
- Cap associated-file `/UF` and `/F` name fallbacks at 4096 bytes (#905).
- Cap structure-tree element names and `/ActualText`, `/Alt`, `/Lang` strings at 4096 bytes (#906).

Measurements were taken on macOS arm64 after warm-up, with byte-identical output and the benchmark gate within tolerance. README render-time history is updated for this release.

## [1.49.0] — 2026-12-19

### Added

- `Document::outline_pages()` / wasm `outlinePages()` — page index of every outline item in depth-first order (#887).
- `Document::named_destination_pages()` / wasm `namedDestinationPages()` — resolved page indexes in name order (#888).
- `Document::form_field_flags()` / wasm `formFieldFlags()` — AcroForm `/Ff` values in document order (#889).
- `Document::form_field_read_only_names()` / wasm `formFieldReadOnlyNames()` — names of fields with the ReadOnly flag (#890).
- `Document::page_piece_applications()` / wasm `pagePieceApplications()` — sorted `/PieceInfo` application names (#891).
- `Document::page_content_stream_count()` / wasm `pageContentStreamCount()` — number of `/Contents` stream entries (#892).
- `Document::page_measurement_subtypes()` / wasm `pageMeasurementSubtypes()` — `/Measure` subtype names (#893).
- `Document::page_link_goto_targets()` / wasm `pageLinkGotoTargets()` — target page indexes for `/GoTo` links (#894).
- `Document::document_part_child_counts()` / wasm `documentPartChildCounts()` — child counts per PDF 2.0 document part (#895).
- `Document::page_label_count()` / wasm `pageLabelCount()` — count of pages with non-empty labels (#896).

### Performance

- Skip transforming and filling glyph outlines that fall completely outside the page canvas: corpus render report 3444.9 ms → 968.9 ms (-71.9%); `stream-1mb` 2821.5 ms → 348.4 ms (-87.7%) on macOS arm64 (#885).
- Buffer `pdf2 search` output: 6,000-hit fixture, median 9.27 ms → 6.14 ms (-33.8%) (#886).

All measured outputs were unchanged; calibration tests pass and the benchmark gate stayed within tolerance. Release-host render history is updated in `README.md` and `docs/render-time-history.json`.

## [1.48.1] — 2026-12-19

### Performance

- Buffer `pdf2 transparency` output: 10,000 pages, 23.94 ms → 19.41 ms (-18.9%; #873).
- Buffer `pdf2 page-content-count` output: 10,000 pages, 22.97 ms → 18.04 ms (-21.5%; #874).
- Buffer `pdf2 measurements` output: 1,024 entries, 15.94 ms → 12.90 ms (-19.1%; #875).
- Buffer `pdf2 page-rotation` output: 10,000 pages, 22.60 ms → 18.15 ms (-19.7%; #876).
- Buffer `pdf2 spans` output: 10,000 pages, 23.62 ms → 19.96 ms (-15.5%; #877).

### Fixed

- `Document::info_fields()` now treats a direct or indirect `/Info null` as absent instead of rejecting the document (#878).
- `Document::page_labels()` now treats a direct or indirect `/PageLabels null` as absent (#879).
- `Document::outlines()` now treats a direct or indirect `/Outlines null` as absent instead of rejecting the document (#880).

### Security

- Cap `/Info` text strings at 4096 bytes (#881).
- Cap `/URI` link-action strings at 4096 bytes (#882).
- Cap `/PieceInfo` application keys at 4096 bytes (#883).

Every measurement was taken on macOS arm64 with 10 runs after warm-up; outputs were byte-identical and the benchmark gate stayed within tolerance. The release-host corpus render wall time is recorded in the README history block and `docs/render-time-history.json`.

## [1.48.0] — 2026-12-19

### Added

- **Page label presence**: `Document::has_page_labels` and the wasm
  `hasPageLabels()` binding report whether a document has page labels.
- **PieceInfo presence**: `Document::page_has_piece_info` and the wasm
  `pageHasPieceInfo(index)` binding report whether a page has piece entries.
- **Measurement presence**: `Document::page_has_measurements` and the wasm
  `pageHasMeasurements(index)` binding report whether a page has `/Measure`
  dictionaries.
- **Geospatial presence**: `Document::page_has_geospatial` and the wasm
  `pageHasGeospatial(index)` binding report whether a page has a `/GEO`
  measure.
- **Requirements presence**: `Document::has_requirements` and the wasm
  `hasRequirements()` binding report whether the catalog has document
  requirements.
- **Annotation flags**: `Document::page_annotation_flags` and the wasm
  `pageAnnotationFlags(index)` binding return annotation `/F` values in order.
- **Content byte count**: `Document::page_content_byte_count` and the wasm
  `pageContentByteCount(index)` binding return the decoded joined content
  length.
- **Document part leaf count**: `Document::document_part_leaf_count` and the
  wasm `documentPartLeafCount()` binding count childless document parts.
- **Clear page transition**: `MutableDocument::clear_page_transition` and the
  wasm `clearPageTransition(index)` binding remove `/Trans` from a page.
- **Clear page duration**: `MutableDocument::clear_page_duration` and the
  wasm `clearPageDuration(index)` binding remove `/Dur` from a page.

## [1.47.1] — 2026-12-19

### Fixed

- **Non-boolean MarkInfo flag**: `/MarkInfo /Marked` values that are not
  booleans are refused as malformed instead of being reported as untagged.
- **Transition key preservation**: editing a page transition now preserves
  existing `/Di`, `/Dm` and `/M` entries instead of replacing the dictionary.
- **Negative page label keys**: negative `/PageLabels /Nums` keys are refused
  as malformed instead of being skipped.

### Performance

- **`pdf2 forms` output**: buffered stdout writer; 4,000-field workload median
  **14.74 ms → 13.00 ms (-11.8%)**, output byte-identical.
- **`pdf2 field-choices` output**: buffered stdout writer; 4,096-option
  workload median **7.00 ms → 5.92 ms (-15.4%)**, output byte-identical.
- **`pdf2 parts` output**: buffered stdout writer; 4,096-node workload median
  **11.56 ms → 8.05 ms (-30.4%)**, output byte-identical.
- **`pdf2 page-units` output**: buffered writer and allocation-free number
  formatting; 10,000-page workload median **27.02 ms → 21.68 ms (-19.8%)**,
  output byte-identical.
- **`pdf2 page-boxes` output**: buffered writer and direct box formatting;
  10,000-page workload median **42.93 ms → 31.54 ms (-26.5%)**, output
  byte-identical.

### Security

- **Measurement strings**: `/Measure` subtype, scale ratio and geospatial text
  strings or names over 4096 bytes are refused.
- **Geospatial text**: coordinate-system names, WKT text and PDU names over
  4096 bytes are refused.
- **Extension strings**: `/Extensions` developer keys and `/BaseVersion`
  strings or names over 4096 bytes are refused.

## [1.47.0] — 2026-12-19

### Added

- **Outline depth**: `Document::document_outline_depth` and the wasm
  `documentOutlineDepth()` binding return maximum bookmark nesting depth.
- **Outline titles**: `Document::outline_titles` and the wasm
  `outlineTitles()` binding return every bookmark title in depth-first order.
- **Named destination names**: `Document::named_destination_names` and the wasm
  `namedDestinationNames()` binding return sorted destination names.
- **Form field count**: `Document::form_field_count` and the wasm
  `formFieldCount()` binding count resolved AcroForm fields.
- **Form field names**: `Document::form_field_names` and the wasm
  `formFieldNames()` binding return fully-qualified field names.
- **Page piece count**: `Document::page_piece_count` and the wasm
  `pagePieceCount(index)` binding count `/PieceInfo` application entries.
- **Document part count**: `Document::document_part_count` and the wasm
  `documentPartCount()` binding count PDF 2.0 `/DPartRoot` nodes.
- **URI link annotations**: `MutableDocument::add_uri_link_annotation` and the
  wasm `addUriLinkAnnotation(index, rect, uri)` binding add a `/Link` with a
  `/URI` action.
- **Clear document language**: `MutableDocument::clear_document_language` and
  the wasm `clearDocumentLanguage()` binding remove the catalog `/Lang`.
- **Open action destination**: `MutableDocument::set_open_action_destination`
  and the wasm `setOpenActionDestination(name)` binding point `/OpenAction` at
  an existing named destination.

## [1.46.1] — 2026-12-19

### Fixed

- **Negative page durations**: `/Dur` values below zero are refused as
  malformed.
- **Negative transition durations**: `/Trans /D` values below zero are refused
  as malformed.
- **Malformed viewer preferences**: wrong-typed name/string preference entries
  are refused while non-boolean flags keep their established false fallback.

### Performance

- **`pdf2 structure` output**: buffered stdout writer; 30,000-element workload
  median **69.68 ms → 45.82 ms (-34.2%)**, output byte-identical.
- **`pdf2 requirements` output**: buffered stdout writer; 4,096-entry workload
  median **10.91 ms → 8.29 ms (-24.0%)**, output byte-identical.
- **`pdf2 intents` output**: buffered stdout writer; 4,096-entry workload
  median **12.97 ms → 10.56 ms (-18.6%)**, output byte-identical.

### Security

- **Form choice options**: `/Opt` export and display strings over 4096 bytes
  are refused.
- **Requirements strings**: `/Requirements` name and string values over 4096
  bytes are refused.
- **Output intent strings**: `/OutputIntents` name and string values over
  4096 bytes are refused.

## [1.46.0] — 2026-12-19

### Added

- **Annotation subtype list**: `Document::page_annotation_subtypes` and the
  wasm `pageAnnotationSubtypes(index)` binding return a page's annotation
  subtypes in declaration order.
- **Link destination pages**: `Document::page_link_pages` and the wasm
  `pageLinkPages(index)` binding return each link's destination page (1-based
  in wasm), or null for non-GoTo actions.
- **Clear page labels**: `MutableDocument::clear_page_labels` and the wasm
  `clearPageLabels()` binding remove the catalog `/PageLabels`.
- **Clear open action**: `MutableDocument::clear_open_action` and the wasm
  `clearOpenAction()` binding remove the catalog `/OpenAction`.
- **Clear viewer preferences**: `MutableDocument::clear_viewer_preferences`
  and the wasm `clearViewerPreferences()` binding remove the catalog
  `/ViewerPreferences`.
- **Annotation title edit**: `MutableDocument::set_page_annotation_title` and
  the wasm `setPageAnnotationTitle(index, annotationIndex, title)` binding
  set or clear an annotation `/T` string.
- **Annotation opacity edit**: `MutableDocument::set_page_annotation_opacity`
  and the wasm `setPageAnnotationOpacity(index, annotationIndex, opacity)`
  binding set an annotation `/CA` constant opacity between 0 and 1.
- **Page duration presence**: `Document::page_has_duration` and the wasm
  `pageHasDuration(index)` binding report whether a page has `/Dur`.
- **Page transition presence**: `Document::page_has_transition` and the wasm
  `pageHasTransition(index)` binding report whether a page has `/Trans`.
- **Annotation subject edit**: `MutableDocument::set_page_annotation_subject`
  and the wasm `setPageAnnotationSubject(index, annotationIndex, subject)`
  binding set or clear an annotation `/Subj` string.

## [1.45.1] — 2026-12-19

### Fixed

- **Indirect link rectangles**: link annotations now resolve an indirect
  `/Rect` before parsing it, matching the annotations reader.
- **Malformed page durations**: non-numeric `/Dur` values are refused as
  malformed instead of silently reporting no duration.
- **Malformed page transitions**: wrong-typed `/Trans` values are refused as
  malformed instead of silently dropped.

### Performance

- **`pdf2 links` output**: buffered stdout writer; 32,768-link workload median
  **82.15 ms → 66.18 ms (-19.4%)**, output byte-identical.
- **`pdf2 associated-files` output**: buffered stdout writer; 4,096-file
  workload median **11.58 ms → 9.10 ms (-21.4%)**, output byte-identical.
- **`pdf2 attachments` output**: buffered stdout writer; 4,096-file workload
  median **11.53 ms → 9.74 ms (-15.5%)**, output byte-identical.

### Security

- **Named-destination keys**: `/Dests` keys and name-tree key strings over
  4096 bytes are refused.
- **Page tree `/Kids`**: a `/Kids` array larger than the document page limit
  is refused before walking its entries.
- **Navigation text exports**: outline titles, annotation/link contents and
  associated/embedded file specification strings over 4096 bytes are refused.

## [1.45.0] — 2026-12-19

### Added

- **Single named-destination reader**: `Document::named_destination` and the
  wasm `namedDestination(name)` binding resolve one name through the bounded
  `/Dests` and `/Names` tree.
- **Named-destination presence**: `Document::has_named_destination` and the
  wasm `hasNamedDestination(name)` binding report whether an exact name
  exists.
- **Page content presence**: `Document::page_has_content` and the wasm
  `pageHasContent(index)` binding report whether a page has any content
  streams.
- **Page resource count**: `Document::page_resource_count` and the wasm
  `pageResourceCount(index)` binding count the page's effective `/Resources`
  entries.
- **Page resource presence**: `Document::page_has_resources` and the wasm
  `pageHasResources(index)` binding report whether a page has resources.
- **Widget presence**: `Document::page_has_widgets` and the wasm
  `pageHasWidgets(index)` binding report whether a page has widget
  annotations.
- **Widget list**: `Document::page_widgets` and the wasm `pageWidgets(index)`
  binding return a page's widget annotations as `{subtype, rect, contents,
  flags}` objects.
- **Outline item count**: `Document::document_outline_count` and the wasm
  `documentOutlineCount()` binding count all outline items, including nested
  children.
- **Annotation flag edit**: `MutableDocument::set_page_annotation_flags` and
  the wasm `setPageAnnotationFlags(index, annotationIndex, flags)` binding
  replace one annotation's `/F` flags.
- **Clear named destinations**: `MutableDocument::clear_named_destinations`
  and the wasm `clearNamedDestinations()` binding remove `/Dests` entries
  while preserving unrelated name trees.

## [1.44.1] — 2026-12-19

### Fixed

- **Indirect annotation flags on edit**: `set_page_annotation_hidden` now
  resolves an indirect `/F` value before toggling the hidden bit, preserving
  every other flag bit.
- **Annotation rectangle normalisation**: `set_page_annotation_rect` and
  `add_link_annotation` normalise inverted rectangle corners before writing
  `/Rect`.
- **Page-label styles**: unknown `/PageLabels /S` style names are refused as
  malformed instead of silently falling back to decimal numbering.

### Performance

- **`pdf2 outlines` output**: buffered stdout writer; 30,000-item workload
  median **48.90 ms → 36.01 ms (-26.4%)**, output byte-identical.
- **`pdf2 annotations` output**: buffered stdout writer; 32,768-annotation
  workload median **72.58 ms → 57.82 ms (-20.3%)**, output byte-identical.
- **`pdf2 destinations` output**: buffered stdout writer; 30,000-destination
  workload median **28.77 ms → 15.77 ms (-45.2%)**, output byte-identical.

### Security

- **Marked-content nesting**: rendering bounds nested `BDC`/`BMC` body scans
  at 256 levels.
- **Viewer preferences**: name and string preference values over 4096 bytes
  are refused.
- **Page dictionary entries**: page property readers refuse page dictionaries
  over 4096 entries before cloning them.

## [1.44.0] — 2026-12-19

### Added

- **Per-page annotation presence**: `Document::page_has_annotations` and the
  wasm `pageHasAnnotations(index)` binding report whether a page has
  annotations.
- **Per-page link presence**: `Document::page_has_links` and the wasm
  `pageHasLinks(index)` binding report whether a page has link annotations.
- **Per-page link count**: `Document::page_link_count` and the wasm
  `pageLinkCount(index)` binding count a page's link annotations through the
  bounded link traversal.
- **Per-page widget count**: `Document::page_widget_count` and the wasm
  `pageWidgetCount(index)` binding count widget annotations on a page.
- **Clear page annotations**: `MutableDocument::clear_page_annotations` and
  the wasm `clearPageAnnotations(index)` binding remove a page's `/Annots`
  array while preserving the page dictionary.
- **Remove one annotation**: `MutableDocument::remove_page_annotation` and
  the wasm `removePageAnnotation(index, annotationIndex)` binding remove one
  `/Annots` entry and preserve its siblings.
- **Annotation rectangle edit**: `MutableDocument::set_page_annotation_rect`
  and the wasm `setPageAnnotationRect(index, annotationIndex, rect)` binding
  replace one annotation's `/Rect`.
- **Annotation contents edit**:
  `MutableDocument::set_page_annotation_contents` and the wasm
  `setAnnotationContents(index, annotationIndex, contents)` binding set or
  clear one annotation's `/Contents` text.
- **Annotation visibility edit**:
  `MutableDocument::set_page_annotation_hidden` and the wasm
  `setAnnotationHidden(index, annotationIndex, hidden)` binding set or clear
  the hidden `/F` flag bit while preserving other flags.
- **Link annotation creation**: `MutableDocument::add_link_annotation` and
  the wasm `addLinkAnnotation(index, rect, targetPage)` binding append a
  `/Link` annotation with an explicit destination page.

## [1.43.1] — 2026-12-19

### Performance

- **Page-label output**: `pdf2 page-labels` now writes through a buffered
  stdout handle, and `Document::page_labels` pre-sizes each label buffer and
  formats decimal numbers into a stack buffer. Measured on macOS arm64,
  10,000 pages with a 2048-byte prefix, `pdf2 page-labels /tmp/labels-2k.pdf`,
  5 runs after warm-up: **32.78 ms → 19.83 ms (-39.5%)**; output byte-identical.
- **Multi-line page listings**: `pdf2 pages` now locks stdout once through a
  buffered writer instead of per line. Measured on macOS arm64, 10,000 pages,
  `pdf2 pages /tmp/labels-2k.pdf`, 5 runs after warm-up: **91.13 ms → 38.63 ms
  (-57.6%)**; output byte-identical.
- **Page-content streaming**: `pdf2 page-content` keeps non-JSON output as
  bytes and writes through the buffered stdout handle, avoiding a full UTF-8
  copy. Measured on macOS arm64, 1,000 content streams (8 MB),
  `pdf2 page-content /tmp/content-big.pdf --page 1`, 5 runs after warm-up:
  **10.14 ms → 8.18 ms (-19.3%)**; output byte-identical.

### Fixed

- **ViewerPreferences `/Direction`**: writing `directionRightToLeft` now emits
  the standard `/R2L` name, and reading accepts `/R2L` plus the legacy `/R`;
  `check-editing.mjs` covers the round trip.
- **Page transition direction**: `pageTransition()` now reads the numeric
  `/Di` value required by the transition dictionary, as well as legacy names;
  a unit test pins `/Di 90`.
- **Malformed page-label values**: `/PageLabels` rules with a non-string
  `/P`, non-name `/S` or non-positive/non-integer `/St` now return
  `Error::Malformed` instead of silently falling back to defaults.

### Security

- **Page-label prefix bound**: `/PageLabels /P` prefixes longer than 4096
  bytes are refused on read and when writing ranges, preventing repeated large
  allocations per page.
- **Catalog value bound**: catalog string and name reads refuse values over
  4096 bytes, bounding `/Lang`, `/PageMode` and `/PageLayout` allocations.
- **Page property name bound**: `/Tabs` and `/Trans` name values over 4096
  bytes are refused by the page property readers.

## [1.43.0] — 2026-12-19

### Added

- **Catalog page-mode reader**: `Document::document_page_mode` and the wasm
  `documentPageMode()` binding read the catalog `/PageMode` name, round-tripping
  `setDocumentPageMode`.
- **Catalog page-layout reader**: `Document::document_page_layout` and the wasm
  `documentPageLayout()` binding read `/PageLayout`, round-tripping
  `setDocumentPageLayout`.
- **Catalog language reader**: `Document::document_language` and the wasm
  `documentLanguage()` binding read `/Lang`, round-tripping
  `setDocumentLanguage`.
- **Page tab-order reader**: `Document::page_tab_order` and the wasm
  `pageTabOrder(index)` binding read a page's `/Tabs` order, round-tripping
  `setPageTabOrder`.
- **Page duration reader**: `Document::page_duration` and the wasm
  `pageDuration(index)` binding read `/Dur` as seconds, round-tripping
  `setPageDuration`.
- **Page transition reader**: `Document::page_transition` and the wasm
  `pageTransition(index)` binding return the `/Trans` style, duration,
  dimension, motion and direction, round-tripping `setPageTransition`.
- **Page annotation count**: `Document::page_annotation_count` and the wasm
  `pageAnnotationCount(index)` binding count a page's annotations through the
  bounded annotation traversal.
- **Append page content**: `MutableDocument::append_page_content` and the wasm
  `appendPageContent(index, content)` binding add a content stream after the
  page's existing streams while preserving resources and boxes.
- **Prepend page content**: `MutableDocument::prepend_page_content` and the wasm
  `prependPageContent(index, content)` binding add a content stream before the
  page's existing streams while preserving resources and boxes.
- **Clear page content**: `MutableDocument::clear_page_content` and the wasm
  `clearPageContent(index)` binding remove a page's `/Contents` while keeping
  its boxes and resources.

## [1.42.1] — 2026-12-18

### Performance

- **Page counting**: `Document::page_count` walks the page tree without
  materializing page models. Measured on macOS arm64, 5,000 pages with 80 font
  resource entries each, `pdf2 info /tmp/heavy-pages.pdf`, 5 runs after
  warm-up: **122.6 ms → 108.1 ms (-11.8%)**; output unchanged.
- **First-page lookup**: `Document::page(0)` resolves only the first page leaf
  without walking the whole page tree. Measured on macOS arm64, 5,000 pages
  with 80 font resource entries each, `pdf2 page-boxes /tmp/heavy-pages.pdf
  --page 1`, 5 runs after warm-up: **147.5 ms → 126.8 ms (-14.0%)**; output
  unchanged.
- **Fragment named destinations**: `fragment_destination` looks up the named
  destination through the catalog instead of building and sorting every named
  destination. Measured on macOS arm64, 30,000 named destinations,
  `pdf2 fragment /tmp/named-dests.pdf '#nameddest=Name29999'`, 5 runs after
  warm-up: **21.1 ms → 12.5 ms (-40.8%)**; output unchanged.

### Fixed

- **Indirect annotation appearance states**: `/AS` is resolved through
  indirect references before selecting an appearance state; an inline fixture
  proves the chosen state paints.
- **Indirect destination kind names**: a destination array's `/Kind` name is
  resolved through indirect references before mapping it to
  `DestinationKind`; a link destination fixture covers the case.
- **Indirect annotation hidden flags**: annotation `/F` flags are resolved
  through indirect references before deciding visibility; an inline
  hidden-annotation fixture covers the case.

### Security

- **Soft-mask recursion depth**: image recursion depth is carried through
  `/SMask` decoding and chains deeper than 8 are refused, matching `/Mask`; a
  self-referential soft-mask fixture reports `Do` instead of looping.
- **Sampled function dimensions**: sampled `/Size` arrays with more than 32
  input dimensions are refused; a unit test pins the bound.
- **Embedded name-tree kids**: `/EmbeddedFiles` name-tree nodes with more than
  4096 `/Kids` entries are refused on the write path; a bounded fixture pins
  the limit.

## [1.42.0] — 2026-12-18

### Added

- **Wasm form flag bindings**: `setFieldRequired`, `setFieldNoExport`,
  `setFieldMultiline` and `setFieldComb` write or clear the corresponding
  `/Ff` bits through the existing overlay setters; `check-editing.mjs` covers
  each round trip.
- **`setMarked(marked)`**: write or clear the catalog's `/MarkInfo /Marked`
  flag through `MutableDocument::set_marked` and the wasm binding, covered by
  `isTagged()` in `check-editing.mjs`.
- **`setOpenActionUri(uri)`**: write a catalog `/OpenAction` URI action through
  `MutableDocument::set_open_action_uri` and the wasm binding.
- **`replacePageContent(index, content)`**: replace a page's `/Contents` with
  one new content stream through `MutableDocument::replace_page_content` and
  the wasm binding.
- **`setViewerPreferences(preferences)`**: write the supported
  `/ViewerPreferences` booleans and names through
  `MutableDocument::set_viewer_preferences`, preserving unrelated entries.
- **`pageContentStreams(index)`**: return each page content stream's object id
  and decoded length in paint order.
- **`attachmentDescription(name)`**: return the filename and description of a
  named embedded file.

## [1.41.3] — 2026-12-18

### Fixed

- **Indirect appearance matrices**: `/Matrix` entries on annotation
  appearances, nested form XObjects, tiling patterns and shadings are now
  resolved through indirect references before placement; inline regression
  fixtures cover annotation and form matrices.
- **XMP named entities**: the common XHTML named entity set is decoded in XMP
  metadata fields (the five XML predefined entities plus typographic,
  currency and accented-letter names); unknown entities remain literal text.
- **Indirect image `/Decode`**: `/Decode` arrays referenced indirectly are
  resolved for image masks, streamed images, DCT images and JBIG2 images; an
  inline inverted-mask fixture proves the decode affects painting.

### Performance

- **Text run appending**: positioned extraction now forwards the decoded run
  string without cloning it before appending to the line. Measured on macOS
  arm64, 30,000 text runs, `pdf2 spans <page> --page 1`, median of 5 runs after
  warm-up: **16.9 ms → 14.9 ms (-11.8%)**; output unchanged.
- **Consecutive text line lookup**: `TextInterpreter::line` checks the last
  extracted line before scanning the whole line list, avoiding quadratic
  scans for runs on the current line. Measured on macOS arm64, 2,000 lines ×
  20 runs, `pdf2 spans <page> --page 1`, median of 5 runs after warm-up:
  **27.2 ms → 11.6 ms (-57.4%, 2.34x)**; output unchanged.
- **Single form field lookup**: `pdf2::field` walks the AcroForm tree and
  stops at the matching fully-qualified field name instead of materializing
  every field, preserving the read-side depth, sibling and field caps.
  Measured on macOS arm64, 4,000 fields, `pdf2 form-field <form> Field0000`,
  median of 5 runs after warm-up: **7.0 ms → 5.1 ms (-27.1%)**; output
  unchanged.

### Security

- **Image mask depth**: `/Mask` stencil recursion is capped at 8 levels so a
  self-referential mask cannot overflow the stack; the renderer reports `Do`
  instead of looping.
- **Aggregate annotation and link cap**: collecting more than 65,536
  annotations or links across all pages in one query is refused with
  `Error::TooMany`; a 17-page × 4,096-annotation fixture pins the bound.
- **Sampled function size cap**: `/FunctionType 0` `/Size` dimensions are
  checked for zero or a product above 16,777,216 samples before evaluation,
  refusing oversized tables with `Error::TooMany`.

## [1.41.2] — 2026-12-18

### Changed

- **Sampled shading evaluation**: `Function::eval` now writes into a reusable
  column-vector scratch buffer (`eval_into`), keeps up to 32 domain inputs on
  the stack, clamps outputs in place and counts active sample axes without a
  `Vec`; shading paint reuses one scratch buffer per page. Measured on opaque
  corpus page `f01f9355a423` page 1 (612x792, scale 1; sampled axial shading)
  on macOS arm64, median of 5 runs of `target/release/pdf2 render <file>
  --page 1 --scale 1 --out /tmp/x.png`: **666.1 ms → 584.6 ms (-12.2%, 1.14x)**;
  output PNG byte-identical.
- **Sampled-axis hoisting**: sampled interpolation computes each active axis's
  low/high index, fraction and stride once per pixel instead of repeating the
  work for every output and interpolation corner. Same page and command:
  **584.6 ms → 442.1 ms (-24.4%, 1.32x)**; output PNG byte-identical.
- **Constant sampled tables**: a sampled function whose `/Size` axes are all 1
  decodes its output samples directly instead of walking all axes and corners
  per pixel. Same page and command: **442.1 ms → 380.5 ms (-13.9%, 1.16x)**;
  output PNG byte-identical.
- **18-input domain buffer**: raised the stack domain buffer from 8 to 32
  values so multi-input sampled functions do not heap-allocate per pixel. Same
  page and command: **380.5 ms → 253.6 ms (-33.3%, 1.50x)**; output PNG
  byte-identical. Across the four changes the same page improved **666.1 ms →
  253.6 ms (-61.9%, 2.63x)**.

`pdf2-bench --check` stays within the 10% tolerance for every change.

## [1.41.1] — 2026-12-18

### Changed

- **Pattern cell clipping**: pattern cells now reuse one bounded `ClipMask`
  buffer instead of cloning and intersecting a full-page mask per cell, and
  pattern fills clip their path mask in place (`raster_clip.rs`). Measured on
  opaque corpus page `c30d117d0e8b` page 1 (595x842, scale 1) on macOS arm64,
  median of 5 runs of `target/release/pdf2 render <file> --page 1 --scale 1
  --out /tmp/x.png`: **7276.0 ms → 197.9 ms (-97.3%, 36.8x)**; output PNG
  byte-identical.
- **Shading mask bounds**: shading paint skips empty mask rows and columns and
  reads coverage row bytes directly instead of calling `ClipMask::alpha` per
  canvas pixel. Measured on opaque corpus page `2b4d820b3cf7` page 2 (612x792,
  scale 1) on macOS arm64, median of 5 runs of the same command with
  `--page 2`: **319.0 ms → 189.3 ms (-40.7%, 1.69x)**; output PNG
  byte-identical.
- **In-place clip intersection**: pending clips, form bboxes and text-render
  clip modes now intersect the current mask in place, zeroing rows outside the
  polygon and gaps inside covered rows instead of allocating a second
  full-page mask. Measured on opaque corpus page `cae91ce7affb` page 33
  (595x842, scale 1) on macOS arm64, median of 5 runs of the same command with
  `--page 33`: **245.9 ms → 213.0 ms (-13.4%, 1.15x)**; output PNG
  byte-identical.
- **Clip span copies**: clip masks compute exact half-open pixel ranges for
  each span and fill, zero or copy those ranges as slices. Measured on opaque
  corpus page `b752aaa15acf` page 1 (1673x1684, scale 1) on macOS arm64, median
  of 5 runs of the same command with `--page 1`: **279.7 ms → 241.5 ms
  (-13.7%, 1.16x)**; output PNG byte-identical.

All four changes keep observable output unchanged; `pdf2-bench --check` stays
within the 10% tolerance.

## [1.41.0] — 2026-12-18

### Features

- **Form editing**: `setFieldMaxLength` writes or clears `/MaxLen`,
  `setFieldQuadding` writes `/Q` (0/1/2), `setFieldDefaultAppearance` writes
  `/DA`, and `setFormSignatureFlags` writes `/AcroForm /SigFlags` with
  validation.
- **Page and document editing**: `setPageTransition` writes or clears `/Trans`
  with validated styles and optional `/D`; `setOpenActionPage` writes
  `/OpenAction [pageRef /Fit]`.
- **Inspection helpers**: `xrefEntry` returns one cross-reference entry's kind
  and offset/generation or stream/index; `pageObjectId` returns a page's
  indirect object id; `pageSummary` returns page geometry, rotation, user unit
  and content count in one object; `renderReport` renders a page and returns
  the unsupported-feature report JSON.

All bindings are covered by `crates/pdf2-wasm/check-editing.mjs`.

## [1.40.1] — 2026-12-18

### Fixed

- **XMP CDATA**: XMP fields containing `<![CDATA[...]]>` now return the literal
  text instead of treating the section as nested markup.
- **Embedded file names**: prefer `/UF` over `/F` in `/Filespec` dictionaries
  (7.11.3), falling back to `/F` when `/UF` is absent.
- **Annotation appearances**: resolve indirect `/Rect`, `/BBox` and nested form
  `/BBox` references before placing annotation appearance streams.

### Changed

- Pre-size annotation and link result vectors from the `/Annots` entry count
  and reserve one slot per page for document-level annotations and links.
- Read direct embedded-file name-tree keys in place instead of resolving every
  key through `Document::resolve`.

### Security

- Cap `/PageLabels` writes at 4096 ranges before sorting.
- Cap XMP metadata writes at the reader's 1 MiB limit.
- Cap the renderer's `/Annots` array at 4096 entries, matching the reader.

## [1.40.0] — 2026-12-18

### Features

- **Page and document editing**: `MutableDocument::move_page` and the wasm
  `movePage` binding reorder a page within its parent's `/Kids` array.
  `duplicatePage` copies a page dictionary and inserts it after the original,
  updating ancestor `/Count`s. `removeAttachment` removes a named
  `/EmbeddedFiles` entry and `clearMetadata` drops `/Metadata`.
- **Page attributes**: `setPageTabOrder` writes or clears `/Tabs`,
  `setPageDuration` writes or clears `/Dur`, and `setDocumentPageMode` /
  `setDocumentPageLayout` validate and write the standard catalog entries.
- **Form field flags**: `setFieldPassword`, `setFieldEditable` and
  `setFieldMultiSelect` set or clear the `/Ff` password, combo-box editable and
  multi-select bits while preserving every other flag.

All editing methods return incrementally updated PDF bytes; the wasm bindings
are covered by `check-editing.mjs`.

## [1.39.1] — 2026-12-18

A second maintenance release closes remaining parser and renderer edge cases, trims dictionary cloning in document inspection, and caps extraction/structure traversal inputs.

### Fixed
- **Type 1 flex accumulation**: `callothersubr` OtherSubr 1 now begins flex and moveto operands accumulate as the 17 flex vectors until OtherSubr 0 emits the two curves; the module documentation reflects `seac` and flex support.
- **UTF-16BE PDF strings**: surrogate pairs now decode to one supplementary character instead of two replacement characters; lone surrogates and a truncated odd byte remain tolerated.
- **PDF dates**: short timezone offsets such as `+02` (minutes default to zero) and lowercase `z` are accepted while trailing junk remains refused.

### Performance
- Borrow the cached catalog and `/ViewerPreferences` dictionary instead of cloning the catalog and preference dictionary twice.
- Borrow the cached page dictionary and reuse a direct `/PieceInfo` dictionary in `page_piece_info`.
- Borrow cached catalog entries in `structure_tree` and `is_tagged`, copying only `/StructTreeRoot` or `/MarkInfo`.

### Security
- Cap text-extraction `q` and marked-content (`BMC`/`BDC`) stacks at 256 entries.
- Cap pending content operand stacks at 4096 in both the renderer and text extractor.
- Cap plain `/Dests` dictionaries at 4096 entries before destination lookup.

## [1.39.0] — 2026-12-18

The wasm editor now covers attachments, bulk `/Info` updates, page insertion, page user units, catalog language and form appearance flags, and adds read-only parity helpers for stream bytes, single form fields, page lookup, xref counts and reader limits. Library callers get matching `MutableDocument` write helpers for page insertion, page user units, language and form appearance state.

### Added
- **wasm `attachFile(name, data, description?)`**: attach an embedded file and return updated PDF bytes.
- **wasm `setInfoFields(fields)`**: update any supplied `/Info` fields in one incremental save; undefined preserves, null clears.
- **wasm `insertPage(index, content?)`** and **`MutableDocument::insert_page`**: insert a page before the chosen page, inheriting its media box and resources and updating tree `/Count`.
- **wasm `setPageUserUnit(index, unit)`** and **`MutableDocument::set_page_user_unit`**: set a positive `/UserUnit` on a page.
- **wasm `setDocumentLanguage(language)`** and **`MutableDocument::set_document_language`**: set the catalog `/Lang`.
- **wasm `setFormNeedAppearances(on)`** and **`MutableDocument::set_form_need_appearances`**: set or clear `/AcroForm /NeedAppearances`.
- **wasm `streamData(object)`**: decoded bytes of a stream object by object number.
- **wasm `formField(name)`**: one named AcroForm field in the same shape as `formFields()`, or null.
- **wasm `pageAt(x, y)`**: zero-based first page containing a point, or -1.
- **wasm `xrefSummary()`**: `{total, free, inUse, compressed}` cross-reference counts.
- **wasm `limits()`**: `{decoded, objects, pages, repaired}` reader limits and recovery state.

All editing methods return incrementally saved PDF bytes through the shared wasm helpers and are covered by `crates/pdf2-wasm/check-editing.mjs`; the new library methods have round-trip/refusal tests in `src/document_edit.rs`.

## [1.38.1] — 2026-12-18

A maintenance release with three rendering/parsing correctness fixes, three allocation reductions on hot document-model paths, and three batch limits that stop pathological inputs from amplifying work.

### Fixed
- **DCT colour-key `/Mask`**: array `/Mask` now applies to `/DCTDecode` samples instead of refusing the pairing; a component-count mismatch is still rejected.
- **Type 1 `seac` accent composition**: composes StandardEncoding base and accent glyphs, shifting the accent by `adx`/`ady`, with recursive compositions bounded.
- **XMP numeric character references**: decimal and hexadecimal `&#...;` references decode; malformed or out-of-range references remain literal.

### Performance
- Borrow cached page dictionaries when collecting annotations and links instead of cloning the page object for `/Annots`.
- Borrow cached page dictionaries while resolving inherited `/TrimBox`, `/BleedBox` and `/ArtBox`; copy only the box values and `/Parent` id.
- Pre-size extraction span vectors and interpreter stacks, and reserve line text for decoded runs before appending.

### Security
- Cap `/EmbeddedFiles` name trees at 4096 entries on `attach_file` so repeated writes cannot walk and rewrite an unbounded array.
- Cap renderer saved graphics states (`q`) and marked-content group nesting at 256 entries instead of growing without bound.
- Cap form `/AP /N` state dictionaries at 4096 entries before `set_button` snapshots them.

## [1.38.0] — 2026-12-18

The wasm editor now covers document metadata and page labels: eight `/Info` setters preserve the other fields, page art boxes join the other page boxes, and page-label ranges can be replaced through the same byte-returning editing API.

### Added
- **wasm `setTitle(title?)`**: set or clear `/Title` while preserving other `/Info` fields.
- **wasm `setAuthor(author?)`**: set or clear `/Author`.
- **wasm `setSubject(subject?)`**: set or clear `/Subject`.
- **wasm `setKeywords(keywords?)`**: set or clear `/Keywords`.
- **wasm `setCreator(creator?)`**: set or clear `/Creator`.
- **wasm `setProducer(producer?)`**: set or clear `/Producer`.
- **wasm `setCreationDate(date?)`**: set or clear `/CreationDate`.
- **wasm `setModDate(date?)`**: set or clear `/ModDate`.
- **wasm `setPageArtBox(index, rect)`**: replace a page's `/ArtBox` from `[x0, y0, x1, y1]`.
- **wasm `setPageLabels(ranges)`**: replace page labels from `[{start, style, prefix, first}, ...]`.

Every setter returns the incrementally saved PDF bytes through the shared editing helpers and is covered by `crates/pdf2-wasm/check-editing.mjs`.

## [1.37.1] — 2026-12-18

This maintenance release fixes indirect reference handling in name trees, choice options and metadata presence, removes avoidable dictionary and string cloning on navigation/form read paths, and caps three remaining dictionary readers.

### Fixed
- **Indirect embedded-file name-tree keys**: resolve an indirect string key in `/Names /EmbeddedFiles` before reading it, so embedded files keep their names instead of reporting an empty name.
- **Indirect choice `/Opt` reference chains**: follow a bounded `/Opt` reference chain (max depth 32) instead of failing with `/Opt must be an array`; cycles are refused.
- **Metadata stream presence**: `Document::has_metadata` resolves `/Metadata` and requires a stream, so a null or non-stream entry no longer disagrees with `metadata()`.

### Performance
- **Choice dictionary borrow**: `Field::choices` borrows the dictionary returned by `Document::get_object` instead of cloning it.
- **Name-tree lookup keys**: compare direct string keys in place in `name_tree_lookup`, resolving only indirect keys.
- **Named-destination keys**: read direct string keys in place while enumerating named destinations.

### Security
- **Geospatial dictionary cap**: refuse `/Measure` and `/GCS`/`/DCS` dictionaries above 4096 entries.
- **Output-intent dictionary cap**: refuse `/OutputIntents` entry dictionaries above 4096 entries.
- **Requirement dictionary cap**: refuse `/Requirements` entry dictionaries above 4096 entries.

## [1.37.0] — 2026-12-18

The WebAssembly bindings now include the document editor: each method applies one `MutableDocument` operation and returns the incrementally saved PDF bytes, so browser callers can add, remove and resize pages, fill and flag form fields, and replace XMP metadata without a server.

### Added
- **wasm `addPage(content?)`**: append a page with a UTF-8 content stream and return the updated bytes (`tests` in `check-editing.mjs`).
- **wasm `removePage(index)`**: drop a zero-based page and return the updated bytes.
- **wasm `fillText(field, value, needAppearances?)`**: set a text or choice field value, optionally forcing or skipping appearance regeneration.
- **wasm `setButton(field, state)`**: choose a button field state such as `On`.
- **wasm `setDefault(field, value)`**: set a field's default value.
- **wasm `setFieldFlag(field, flag, on)`**: set or clear `read-only`, `required`, `no-export`, `multiline` and `comb` field flags.
- **wasm `setPageMediaBox(index, rect)`**: replace a page's `/MediaBox` from `[x0, y0, x1, y1]`.
- **wasm `setPageCropBox(index, rect)`**: replace a page's `/CropBox`.
- **wasm `setPageTrimBox(index, rect)`**: replace a page's `/TrimBox`.
- **wasm `setPageBleedBox(index, rect)`**: replace a page's `/BleedBox`.
- **wasm `setPageRotation(index, degrees)`**: set a page's clockwise rotation.
- **wasm `setMetadata(xmpBytes)`**: replace the document's XMP metadata.

The npm and demo wasm budgets step to 768 KiB and 896 KiB for the editing writer, with the local measurements recorded in `docs/PERFORMANCE.md`. The change also includes the query-speed and demo fixes already on `main` (`perf: avoid quadratic sort for dense scanline crossings` and the render-speed/thumbnail demo updates).

## [1.36.2] — 2026-12-17

This maintenance release fixes rendering, font and parsing failures found while validating every page of a large real-world document corpus, and keeps oversized JPEG scans inside the decoded-bytes budget.

### Fixed
- **Type 1 glyph programs**: the `eexec` cipher key advances on the ciphertext byte in both directions; `hintmask`/`cntrmask` consume the declared stem-hint mask bytes; `/lenIV` defaults to 4 and accepts explicit `-1`; `rlineto`/`rrcurveto` operands apply in path order; `hvcurveto`/`vhcurveto` and `hsbw` width/sidebearing are honoured.
- **Revision 6 encryption**: `/UE` decrypts with the user password's intermediate key instead of using the hash as the file key.
- **Platform font aliases**: non-embedded Arial, Times New Roman and Courier New aliases map to the bundled metric-compatible faces instead of the 5×7 bitmap fallback; indirect `/BaseFont` names resolve.
- **Lab colour spaces**: `/Lab` dictionaries and their white point/range convert through Bradford-adapted XYZ to sRGB.
- **Marked content**: plain visible `BDC`/`BMC` sequences are no-ops instead of pre-scanning to `EMC`; rendering intent, flatness, compatibility delimiters and marked-content point operators are no-ops rather than reported unsupported.
- **Packed and masked images**: 1/2/4-bit samples unpack; Indexed `/Decode [0 255]` selects every palette entry; soft masks behind a non-Flate filter chain survive downscaling; rotated image targets follow the CTM's basis vectors; `/ImageMask` stencils draw.
- **DCT images**: `/Filter [ /FlateDecode /DCTDecode ]` unwraps before decoding; CMYK and YCCK apply the PDF inversion and `/Decode` rules; oversized scans decode at 1/2, 1/4 or 1/8 scale instead of failing the decoded-byte budget.
- **Malformed xref and numeric inputs**: a classic xref table whose offsets disagree with object headers is rebuilt for lookups while `xref()` keeps the file table for strict validation; references to free xref entries resolve to null (7.3.10); finite oversized numeric literals parse as reals.

### Performance
- **JPEG decoding**: `jpeg-decoder` 0.3.2 replaces `zune-jpeg` behind the `dct` feature, adding scale-on-decode for scans drawn smaller than their native resolution. Locally the npm wasm bundle measured 668 582 gzip and the demo bundle 808 120, within the 688 128 and 839 680 budgets.

## [1.36.1] — 2026-12-17

### Fixed
- **Indirect link and annotation rectangles**: `/Rect` arrays resolve indirect coordinate numbers.
- **Indirect page label keys**: page-label number-tree keys resolve indirect integer values.
- **Indirect destination keys**: named-destination name-tree keys resolve indirect string values.

### Performance
- **Destination name-tree walks**: direct `/Kids` arrays are borrowed instead of resolved and cloned.
- **Blend-mode transparency checks**: direct `/BM` names are compared without cloning per entry.
- **XMP metadata attributes**: attribute search avoids formatting a needle string for every field.

### Security
- **`/AcroForm` entry cap**: form dictionaries are limited to 4096 entries before cloning/resolving.
- **Structure tree entry cap**: `/StructTreeRoot` and structure element dictionaries are limited to 4096 entries.
- **Document part entry cap**: `/DPartRoot` and `/DPart` dictionaries are limited to 4096 entries.

## [1.36.0] — 2026-12-17

### Added
- **wasm `hasViewerPreferences()`**: report whether the catalog carries a `/ViewerPreferences` dictionary.
- **wasm `hasAttachments()`**: report whether the document has embedded files.
- **wasm `hasAssociatedFiles()`**: report whether the catalog or a page declares associated files.
- **wasm `hasNamedDestinations()`**: report whether the document has named destinations.
- **wasm `hasOutputIntents()`**: report whether the catalog declares output intents.
- **wasm `hasExtensions()`**: report whether the catalog declares developer extensions.
- **wasm `hasDocumentParts()`**: report whether the document declares PDF 2.0 document parts.
- **wasm `hasStructureTree()`**: report whether the document carries a tagged structure tree.
- **wasm `hasLinks()`**: report whether the document has link annotations.
- **wasm `hasAnnotations()`**: report whether the document has annotations.

## [1.35.1] — 2026-12-17

### Fixed
- **Indirect linearization entries**: `/Linearized`, `/L`, `/O`, `/E`, `/N`, `/T` and the `/H` array now resolve indirect dictionary values.
- **Indirect widget rectangles**: form widget `/Rect` arrays resolve indirect coordinate numbers.
- **Indirect filespec and name-tree entries**: embedded-file `/F` and `/Desc` strings resolve indirect values, and named-destination trees resolve indirect `/Names` arrays.

### Performance
- **Form field extraction**: direct `/Kids` arrays are borrowed instead of cloned at every field node.
- **Transparency group check**: the `/S` subtype is compared as a borrowed name without allocating a `Vec`.
- **XMP metadata parsing**: open and close tags are matched by slice instead of formatting strings for every field.

### Security
- **`/ViewerPreferences` entry cap**: dictionaries are limited to 4096 entries before cloning/resolving.
- **`/MarkInfo` entry cap**: marked-information dictionaries are limited to 4096 entries.
- **`/Resources` entry cap**: page-resource dictionaries are limited to 4096 entries.

## [1.35.0] — 2026-12-17

### Added
- **wasm `fileSize()`**: report the length of the original document bytes.
- **wasm `xrefCount()`**: report the number of cross-reference entries.
- **wasm `trailerSize()`**: report the trailer's direct `/Size` entry.
- **wasm `isLinearized()`**: report whether the first object carries a `/Linearized` dictionary.
- **wasm `streamPayloadOffset(number)`**: report a stream object's payload file offset.
- **wasm `pageLabel(index)`**: return one page's label.
- **wasm `pageIndexForLabel(label)`**: find the zero-based page index for a label.
- **wasm `pagesAt(x, y)`**: list zero-based page indexes whose media box contains a point.
- **wasm `hasOutlines()`**: report whether a top-level bookmark tree exists.
- **wasm `hasForms()`**: report whether the document has any AcroForm fields.

## [1.34.1] — 2026-12-17

### Fixed
- **Indirect declared page count**: `Document::declared_page_count` resolves an indirect `/Pages /Count` integer.
- **Indirect form `MaxLen`**: `Field::max_length` resolves `/MaxLen` on the field dictionary and its first widget.
- **Indirect embedded-file name tree**: `Document::embedded_files` resolves indirect `/Names` and `/Kids` arrays.

### Performance
- **Transparency page borrow**: `Document::page_uses_transparency` borrows the cached page and its resources instead of cloning both.
- **Document parts cycle tracking**: `Document::document_parts` tracks visited ids in a `BTreeSet`, avoiding quadratic membership scans on wide part trees.
- **Page box resolution**: `box_of` reads direct page-box arrays and direct numeric entries without cloning through `resolve`.

### Security
- **Blend mode cap**: `/BM` arrays in graphics states are capped at 4096 entries before iteration.
- **Measurement annotation cap**: `Document::measurements` caps a direct `/Annots` array before resolving it.
- **Extensions pre-clone cap**: `Document::extensions` caps a direct `/Extensions` dictionary before resolving it.

## [1.34.0] — 2026-12-17

### Added
- **CLI `limits`**: report active decoded-stream, object and page limits plus repair state.
- **CLI `contains-object`**: report whether an object number exists in the cross-reference table.
- **CLI `xref-summary`**: summarize free, in-use and compressed cross-reference entries.
- **CLI `stream-offset`**: report the file offset of a stream object's payload when it lies in the file.
- **CLI `page-at`**: list pages whose media box contains a given point.
- **wasm `objectLimit()`**: expose the current object-count budget.
- **wasm `setObjectLimit(limit)`**: set the object-count budget.
- **wasm `pageLimit()`**: expose the current page-count budget.
- **wasm `setPageLimit(limit)`**: set the page-count budget.
- **wasm `containsObject(number)`**: report whether an object number exists.

## [1.33.1] — 2026-12-17

### Correctness
- **Indirect `/AcroForm /Fields`**: the form field array may be an indirect object; it is now resolved while preserving field references for write paths.
- **Viewer preference flags**: malformed references in boolean `/ViewerPreferences` entries now report the resolution error instead of being treated as `false`.
- **Transparency group subtype**: a malformed `/Group /S` reference now reports the error instead of silently classifying the page as opaque.

### Performance
- **Page helper lookups**: `measurements`, `geospatial` and `fragment_destination` read the page object id through the cached page list instead of cloning the whole `Page` (including its resources dictionary).

### Security
- **`/Info` entry cap**: `/Info` dictionaries are limited to 4096 entries before cloning/resolving.
- **Choice option cap**: `/Opt` arrays and nested option arrays are limited to 4096 entries before deep resolution.
- **`/AF` pre-clone cap**: direct `/AF` arrays are capped at 4096 entries before resolution.

## [1.33.0] — 2026-12-17

### Added
- **`pdf2 spans` CLI**: print each extracted text line with its page-space bounding box in text and `--json`, with page selection.
- **`pdf2 glyphs` CLI**: run the traced renderer and print each painted glyph's text, position, advance and size in text and `--json`.
- **`pdf2 metadata-fields` CLI**: print the parsed XMP title, creator, description, producer and dates, or report that no packet exists.
- **`pdf2 page-content-count` CLI**: report the number of content streams attached to each selected page.
- **`pdf2 associated-file-data` CLI**: decode and write one catalog or page `/AF` stream by index.
- **`pdf2 add-page --content`**: write initial content-stream bytes when appending a page; without the flag the page stays blank.
- **wasm `associatedFileData(index)`**: decode an associated file `/AF` stream as a `Uint8Array`.
- **wasm `repaired()`**: report whether opening had to rebuild a damaged cross-reference table.
- **wasm `decodedLimit()`**: return the current decoded-stream byte budget.
- **wasm `setDecodedLimit(bytes)`**: change the decoded-stream byte budget for subsequent stream decodes.

## [1.32.1] — 2026-12-17

### Fixed
- **Indirect trailer `/ID`**: `Document::identifier` resolves an indirect `/ID` array and indirect byte strings instead of returning `None`.
- **Integer `/UserUnit`**: `Document::page_user_unit` accepts integer `/UserUnit` values as well as reals; `/UserUnit 2` now reports `2.0` instead of falling back to `1.0`.
- **Indirect page-box numbers**: `/MediaBox`, `/CropBox`, `/TrimBox`, `/BleedBox` and `/ArtBox` arrays resolve indirect integer and real entries before constructing the rectangle.

### Performance
- **Requirements array borrow**: `Document::requirements` borrows a direct `/Requirements` array instead of cloning it before iteration.
- **Link action borrow**: `Document::links`/`links_on` borrow direct `/A`, `/Dest` and `/URI` objects instead of cloning them for every link.
- **Piece-info page lookup**: `Document::page_piece_info` reads the page id from the cached page slice instead of cloning the whole `Page` (resources and content vector) on every call.

### Security
- **Raw XMP cap**: `Document::metadata` uses the 1 MiB XMP packet limit shared with `metadata_fields` and the parser, refusing oversized `/Metadata` streams before allocation.
- **Embedded-file list cap**: the `/EmbeddedFiles` name-tree walk refuses more than 4096 accepted files with `Error::TooMany` instead of allowing a flat `/Names` array to allocate tens of thousands of entries.
- **Direct `/PieceInfo` pre-clone cap**: a direct `/PieceInfo` dictionary is checked against the 4096-entry limit before `resolve` clones it; indirect dictionaries keep the post-resolve cap.

## [1.32.0] — 2026-12-17

### Added
- **`pdf2 page-boxes` CLI**: reports each page's effective media, crop, trim, bleed and art boxes in text and `--json`, with page selection.
- **`pdf2 page-labels` CLI**: prints the page labels from the catalog `/PageLabels` tree in text and `--json`.
- **`pdf2 page-rotation` CLI**: reports each page's effective `/Rotate` in degrees in text and `--json`.
- **`pdf2 form-field` CLI**: reports one named AcroForm field's kind, value, default, flags and widget rectangles, or `null`/`none` when absent.
- **`pdf2 set-default` CLI**: sets a form field's default `/DV` value and writes an incremental copy.
- **`pdf2 set-page-labels` CLI**: writes a `/PageLabels` range (start page, style, prefix and first number) and an incremental copy.
- **`pdf2 xmp` CLI**: prints the raw catalog XMP packet or writes it to `--out`, with an absent packet reported as an input error.
- **wasm `formFields()`**: returns every AcroForm field with name, kind, value, default, flags and widget rectangles.
- **wasm `pageContentCount(index)`**: returns the number of content streams attached to a page.
- **wasm `hasMetadata()`**: reports whether the catalog carries an XMP `/Metadata` stream.

## [1.31.1] — 2026-12-17

### Fixed
- **Indirect page `/Rotate`**: page and page-tree `/Rotate` values may be indirect integers; they are now resolved before validation and normalisation, so indirect rotations produce the intended page orientation.
- **Indirect page `/Contents` array**: a page `/Contents` reference to an array of stream references now resolves that array instead of treating the array object as a content stream; a single stream reference stays intact.
- **Indirect page `/Type`**: page-tree nodes with an indirect `/Type /Page` name are now recognised as pages instead of being rejected as malformed tree nodes.

### Performance
- **Named destinations**: `Document::named_destinations` resolves each destination while walking `/Dests` and the name tree instead of cloning every value into an intermediate `Vec<Object>`.
- **OpenAction**: `Document::open_action` borrows a direct `/OpenAction` array, dictionary or string instead of cloning it before reading.
- **Page annotations**: `Document::annotations_on` moves a direct `/Annots` array out of the fetched page dictionary instead of cloning it.

### Security
- **Requirements array cap**: `Document::requirements` checks the 4096-entry limit before cloning a direct `/Requirements` array (and checks indirect arrays before returning them).
- **Output intents cap**: `Document::output_intents` checks a direct `/OutputIntents` array against the 4096-entry limit before resolving/cloning it.
- **Page-label arrays cap**: `Document::page_labels` checks direct `/PageLabels` `/Nums` and `/Kids` arrays against the label-tree limit before resolving/cloning them.

## [1.31.0] — 2026-12-16

### Added
- **`pdf2 rotate` CLI**: set one page's `/Rotate` (a multiple of 90 degrees) and write an incremental copy to `--out`.
- **`pdf2 remove-page` CLI**: delete a page by number and write an incremental copy, updating the page tree and declared count.
- **`pdf2 add-page` CLI**: append a blank page inheriting the document's box and resources and write an incremental copy.
- **`pdf2 fill` CLI**: set a text or choice field value and write an incremental copy, with `--need-appearances` for viewers that regenerate appearances.
- **`pdf2 set-button` CLI**: choose a button appearance state (`On`/`Off`) and write an incremental copy.
- **`pdf2 set-info` CLI**: update trailer `/Info` fields (`--title`, `--author`, `--subject`, `--keywords`, `--creator`, `--producer`, `--creation-date`, `--mod-date`) while preserving unspecified fields; invalid dates are refused.
- **`pdf2 set-metadata` CLI**: replace the catalog XMP packet from a file and write an incremental copy.
- **`pdf2 set-field-flag` CLI**: set or clear a form field's read-only, required, no-export, multiline or comb `/Ff` bit while preserving other bits.
- **`pdf2 set-box` CLI**: set one page's `/MediaBox`, `/CropBox`, `/TrimBox`, `/BleedBox` or `/ArtBox` from four rectangle numbers and write an incremental copy.
- **`pdf2 attach` CLI**: embed a file under a name with an optional description and write an incremental copy.
- **wasm `pageRotation(index)`**: returns the page's effective `/Rotate` in degrees clockwise (0, 90, 180 or 270).

## [1.30.1] — 2026-12-16

### Fixed
- **CFF `/FontMatrix` scaling**: embedded CFF subsets with a non-default Top DICT `/FontMatrix` (such as 2048-unit `/Type1C` subsets) are now normalized by that matrix when outlines are extracted. Previously `wrap_cff` assumed a 1000-unit em, so those glyphs were drawn 2.048× oversized and overlapped; text in affected PDFs now renders at its intended size.
- **Indirect entries**: outline `/Title`, `/F` and `/GoTo` action `/S`, form field `/T`, `/FT`, `/Ff`, `/DA`, `/Q`, `/Kids` and widget `/Subtype`/`/Rect`, and structure `/S` and `/K` array references now resolve indirect objects. Direct `/Kids` arrays keep their child references so form writes still find the field object id.
- **Resource caps**: filter chains are capped at 64 filters, associated files at 4096 entries across the catalog and pages, and concatenated page content streams at the document's decoded-byte limit, closing three amplification paths.

### Performance
- **Read-path allocations**: `links`, `annotations`, `associated_files`, `search`, `search_matches` and destination page lookup iterate the cached page slice instead of cloning the whole page vector; page-tree `/Kids` arrays are no longer cloned on direct arrays; and `/DecodeParms` dictionaries are moved into filter specs instead of cloned twice.

### Changed
- **Browser demo**: the demo now surfaces the full wasm document model — outlines and named destinations, metadata and XMP, tagged structure, attachments and associated files, output intents and profiles, permissions, page labels/boxes/UserUnit/transparency, links and annotation overlays, form field choices, a complete document/page inspector, and a Page PNG export through `renderPage`.
- **Browser demo navigation**: adds continuous scrolling with lazily rendered page canvases, text layers and link overlays; a thumbnail rail with aspect-reserved miniature previews and page labels; active-page tracking in contents and thumbnails; page-number jump; and viewer settings for continuous mode, thumbnails and resuming the last sample and page, persisted in localStorage. Nested bookmarks and named destinations start collapsed and build on demand, with bounded Contents/structure panels so large PDFs (CUDA guide: 3 000+ bookmarks, 2 000+ destinations) no longer expand the sidebar to 100 000 px.

## [1.30.0] — 2026-12-16

### Added
- **`pdf2 fragment` CLI**: resolves URI fragment destinations (`#page=`, `#nameddest=` and bare names) in text and `--json`.
- **`pdf2 field-choices` CLI**: lists `/Opt` export and display options of a named choice field.
- **`pdf2 declared-pages` CLI**: reports the declared `/Pages /Count` against the actual page count.
- **`pdf2 output-profile` CLI**: extracts a selected output intent's `/DestOutputProfile` stream to a file.
- **`pdf2 page-content` CLI**: prints decoded content streams of one page or every page.
- **`pdf2 stream-data` CLI**: decodes one object stream and prints its bytes as text or JSON.
- **wasm `fragmentDestination(uri)`**: resolves URI fragment destinations to `{page, kind}` objects or `null`.
- **wasm `fieldChoices(name)`**: returns `/Opt` export/display options of a named field or `null`.
- **wasm `declaredPageCount()`**: returns the declared `/Pages /Count` integer.
- **wasm `attachmentData(name)`**: returns an embedded file's decoded bytes as a `Uint8Array`.
- **wasm `outputIntentProfile(index)`**: returns an output intent's decoded profile bytes as a `Uint8Array` or `null`.
- **wasm `pageContent(index)`**: returns a page's decoded content stream bytes as a `Uint8Array`.

## [1.29.1] — 2026-12-16

### Fixed
- **Structure language inheritance**: structure elements now inherit `/Lang` from their nearest ancestor when they carry none, matching the documented `StructNode::language` contract.
- **Indirect page-label rules**: `/PageLabels` rule dictionaries resolve indirect `/P`, `/S` and `/St` values instead of ignoring them.
- **Indirect link fields**: `Document::links`/`links_on` resolve indirect link `/Subtype`, action `/S` and annotation `/Contents` objects.
- **Indirect tagged flag**: `Document::is_tagged` resolves an indirect `/MarkInfo /Marked` boolean for both true and false values.

### Performance
- **Geospatial page dictionary**: `Document::geospatial` moves the fetched page dictionary into the measure read instead of cloning it.
- **Page-label formatting**: `Document::page_labels` writes decimal, roman and letter labels directly into the result via `core::fmt::Write` instead of allocating temporary `format!` strings per page.
- **Annotation subtype conversion**: `Document::annotations_on` converts a resolved `/Subtype` name directly to the result `String` without an intermediate byte vector.
- **Document-part arrays**: `Document::document_parts` borrows direct `/DParts` arrays instead of cloning them before traversal.

### Security
- **Choice `/Opt` cap**: `Field::choices` refuses `/Opt` arrays above 4096 entries with `Error::TooMany` before building options.
- **Form `/Kids` cap**: the form field walk refuses `/Kids` arrays above 4096 entries before cloning or recursing.
- **Pre-clone `/Annots` cap**: direct page `/Annots` arrays are length-checked before cloning, returning `Error::TooMany` without the extra copy.
- **Encoding `/Differences` cap**: `Encoding::apply_differences` refuses arrays above 4096 entries with `Error::TooMany`.

## [1.29.0] — 2026-12-16

### Added
- **`pdf2 requirements` CLI**: lists catalog `/Requirements` entries with requirement type, subtype, version and info in text and `--json`.
- **`pdf2 extensions` CLI**: lists developer extensions with base version and extension level in text and `--json`.
- **`pdf2 structure` CLI**: reports `/MarkInfo /Marked` and prints the tagged structure tree, including actual text, alternate text and language, in text and `--json`.
- **`pdf2 document-id` CLI**: prints the trailer `/ID` permanent and changing identifiers as hex strings, or absence.
- **`pdf2 permissions` CLI**: decodes encrypted `/P` permission bits into print, modify, copy, annotate, fill forms, accessibility, assemble and high-quality-print booleans.
- **`pdf2 linearization` CLI**: prints first-object `/Linearized` fields (`/L`, `/O`, `/E`, `/N`, `/T`, `/H`) in text and `--json`.
- **`pdf2 page-units` CLI**: lists each page's effective `/UserUnit` and media-box dimensions in text and `--json`.
- **wasm `requirements()`**: returns catalog requirement entries as `{requirementType, subtype, version, info}` objects.
- **wasm `extensions()`**: returns developer extensions as `{developer, baseVersion, extensionLevel}` objects.
- **wasm `isTagged()`**: returns whether `/MarkInfo /Marked` declares the document tagged.
- **wasm `structureTree()`**: returns the tagged document structure tree as nested element/content/marked objects, or `null`.
- **wasm `openAction()`**: returns the catalog `/OpenAction` as a uri, goto or other action object, or `null`.
- **wasm `pageUserUnit(index)`**: returns the page's effective `/UserUnit` as a number.
- **wasm `pagePieceInfo(index)`**: returns one page's `/PieceInfo` application entries as `{application, lastModified, privateType}` objects.

## [1.28.1] — 2026-12-16

### Fixed
- Page-box setters normalise an inverted `Rect` through `Rect::new` before
  writing `/MediaBox`, `/CropBox`, `/TrimBox`, `/BleedBox` or `/ArtBox`.
- `MutableDocument::set_field_flag` resolves an indirect `/Ff` value before
  preserving its bits, so a second flag edit no longer drops existing flags.
- `Document::measurements` refuses `/Annots` arrays above 4096 entries with
  `Error::TooMany` instead of silently truncating the measurement list.

### Performance
- `Document::page_content` reuses the first decoded content stream as the
  output buffer for multi-stream pages, avoiding an extra allocation and copy.
- `Document::page_boxes` moves page-tree dictionaries instead of cloning them
  twice while resolving effective boxes.
- `Document::page_piece_info` moves the page dictionary instead of cloning it
  twice while reading `/PieceInfo`.

### Security
- `/AF` arrays on catalogs and pages are capped at 4096 entries with
  `Error::TooMany { what: "/AF entries", limit: 4096 }`.
- Page `/Contents` arrays are capped at 4096 content streams with
  `Error::TooMany { what: "page content streams", limit: 4096 }`.
- `/DParts` child arrays and total document-part output are capped at 4096
  entries before recursion.

## [1.28.0] — 2026-12-16

### Added
- **`pdf2 destinations` CLI**: lists named destinations with resolved page and
  destination kind in text and `--json`.
- **`pdf2 open-action` CLI**: reports the catalog `/OpenAction` as URI, GoTo
  or other, and notices absence.
- **`pdf2 parts` CLI**: prints the PDF 2.0 `/DPartRoot` hierarchy with ids,
  parents and children.
- **`pdf2 pieces` CLI**: lists `/PieceInfo` application entries for a page or
  `--all`, including `/LastModified` and `/Private` type.
- **`pdf2 associated-files` CLI**: lists catalog and page `/AF` files with
  scope, filename, description, relationship and stream id.
- **`pdf2 intents` CLI**: lists catalog `/OutputIntents` with subtype,
  identifiers, condition, registry, info and destination profile.
- **`pdf2 viewer` CLI**: prints catalog `/ViewerPreferences` flags and display
  modes in text and `--json`.
- **wasm `documentParts()`**: returns the document-part hierarchy as
  `{id, parent, children}` objects.
- **wasm `associatedFiles()`**: returns catalog and page associated files as
  `{page, filename, description, relationship, stream}` objects.
- **wasm `permissions()`**: decodes `/P` access permissions into a structured
  object or `null` when unencrypted.

## [1.27.0] — 2026-12-16

### Fixed
- **Button fill validation before write**: `MutableDocument::set_button` now
  checks the target widget `/AP` state before writing field `/V`, so a rejected
  state leaves the document unchanged.
- **Odd page-label `/Nums` arrays**: `Document::page_labels` refuses a
  `/PageLabels /Nums` array with an odd number of elements instead of silently
  dropping the trailing key.
- **Indirect page-tree `/Count` on removal**: `remove_page` resolves an
  indirect `/Count` before decrementing it, keeping the declared count right.
- **Output intent bound**: `/OutputIntents` arrays above 4096 entries are
  refused with `Error::TooMany` before decoding their entries.
- **AcroForm field bound**: `/AcroForm /Fields` arrays above 4096 entries are
  refused with `Error::TooMany` before walking fields.
- **Direct named-destination bound**: a catalog `/Dests` dictionary above 4096
  entries is refused with `Error::TooMany` before resolving destinations.

### Performance
- **Text extraction resource borrow**: `TextInterpreter` borrows the page
  resources dictionary instead of cloning it per extraction. On the fixtures
  benchmark allocations fell 12 183 -> 11 822 and allocated bytes 1 088 966 ->
  1 073 891.
- **Unfiltered content streams**: `stream_data` consumes an unfiltered,
  unencrypted stream payload instead of copying it twice. Fixtures benchmark:
  allocations 12 183 -> 12 046, allocated bytes 1 088 966 -> 1 077 530.
- **Filtered stream decode**: filtered `stream_data` decodes from the owned
  stream payload instead of copying it into a new buffer first. Fixtures
  benchmark: allocations 12 183 -> 12 181, allocated bytes 1 088 966 ->
  1 087 172.

## [1.26.0] — 2026-12-16

### Added
- **`pdf2 forms` CLI**: lists AcroForm fields with name, kind, current value,
  default value and flags in text and JSON.
- **wasm page links**: `PdfDocument.links(index)` returns each link
  annotation's rectangle, action kind, target and contents for URI, GoTo and
  other actions.
- **wasm document outline**: `PdfDocument.outlines()` returns the bookmark tree
  as nested title/open/bold/italic/page/children objects.
- **wasm page annotations**: `PdfDocument.annotations(index)` returns each
  annotation's subtype, rectangle, contents and `/F` flags.
- **wasm named destinations**: `PdfDocument.namedDestinations()` returns each
  named destination's name, resolved page and destination kind.
- **wasm embedded files**: `PdfDocument.attachments()` returns each embedded
  file's name, filename, description and object id.
- **wasm document identifiers**: `PdfDocument.documentId()` returns the
  trailer `/ID` permanent and changing identifiers as hex strings.
- **wasm output intents**: `PdfDocument.outputIntents()` returns each output
  intent's subtype, condition identifier, condition, registry and info.
- **wasm viewer preferences**: `PdfDocument.viewerPreferences()` returns the
  boolean viewing flags, non-full-screen page mode and duplex setting.
- **wasm linearization data**: `PdfDocument.linearization()` returns the first
  object's linearization dictionary fields (version, lengths, page count,
  xref offset).

## [1.25.1] — 2026-12-16

### Fixed
- **Calendar validation in PDF dates**: `PdfDate::parse` now rejects days
  past the end of the month (Feb 30, Apr 31 and non-leap Feb 29) instead of
  accepting impossible dates, while leap days (`2024-02-29`, `2000-02-29`)
  parse; tests cover all cases.

### Performance
- **Unfiltered stream decoding**: `decode_stream_with_limit` returns the
  stream bytes directly after the limit check instead of copying them again
  in `decode_chain`; `pdf2-bench --runs 1` against the same tree measured
  `fixtures` allocations 12 324 -> 12 183 and bytes 1 100 586 -> 1 088 966,
  `pages-100` 9 982 -> 9 782 allocations and 1 048 154 -> 1 040 574 bytes,
  `pages-1000` 98 491 -> 96 491 allocations and 10 454 722 -> 10 376 942
  bytes.

### Security
- **Transparency resource bounds**: `Document::page_uses_transparency`
  refuses `/ExtGState` and `/XObject` dictionaries above 4096 entries with
  `Error::TooMany` before walking them; regression test covers the cap.

## [1.25.0] — 2026-12-16

### Added
- **`pdf2 measurements` CLI**: lists page and annotation measurement
  dictionaries (`subtype`, scale ratio) for one page or `--all` in text and
  JSON, with a synthetic measure regression.
- **`pdf2 geospatial` CLI**: prints a page's `/GEO` measure bounds,
  GCS/DCS, PDU, GPTS, LPTS and PCSM in text and JSON, with a synthetic
  geospatial regression and absent handling.
- **`pdf2 transparency` CLI**: reports Annex Q page transparency for one page
  or `--all` in text and JSON; `alpha.pdf`, `text.pdf` and `--all` are pinned.
- **wasm `measurements(index)`**: returns page and annotation measurement
  entries as `{subtype, scaleRatio}` objects, with measured-page and absence
  checks in `check.mjs`.
- **wasm `geospatial(index)`**: returns the geospatial dictionary as an object
  or `null` (bounds, GCS/DCS, PDU, GPTS, LPTS, PCSM), with a synthetic `/GEO`
  page and absence check; wasm budgets step to 612 KiB npm and 748 KiB demo
  with the measured cause recorded.

## [1.24.0] — 2026-12-16

### Added
- **`pdf2 links` CLI**: lists every link annotation with page, object id,
  rectangle, contents and resolved URI/GoTo target in text and `--json`,
  including a URI and self-page GoTo regression.
- **`pdf2 outlines` CLI**: prints the bookmark tree with indentation and page
  targets, and exposes the nested tree as JSON.
- **`pdf2 search` CLI**: finds a phrase (case-insensitively) and prints each
  match's page, matched text and rectangle in text and JSON; an empty result
  prints nothing.
- **wasm page transparency**: `PdfDocument.pageUsesTransparency(index)` wraps
  the Annex Q determination, with opaque and transparent fixture checks in
  `check.mjs`.

## [1.23.1] — 2026-12-16

### Fixed
- **Page `/UserUnit` is not inheritable**: `Document::page_user_unit` now
  reads only the page dictionary instead of walking `/Parent` and applying a
  stray page-tree node value; a page under a parent with `/UserUnit 2`
  measures `1.0`. `tests/pages.rs#user_unit_is_not_inherited_from_a_page_tree_node`
  pins the rule and `cropbox.pdf` still reads its page-local `2.0`.

### Performance
- **Single-stream page content**: `Document::page_content` returns the
  decoded stream directly for pages with one `/Contents` stream instead of
  copying it into a second buffer; multi-stream joining is unchanged and
  `tests/pages.rs` pins the bytes. Measured against the same tree with
  `pdf2-bench --runs 1`: `pages-1000` allocations 100 491 -> 98 491 and
  `alloc_bytes` 10 532 502 -> 10 454 722; `pages-100` 10 182 -> 9 982
  allocations and 1 055 734 -> 1 048 154 bytes.

### Security
- **Annotation list bound**: a page `/Annots` array above 4096 entries is
  refused with `Error::TooMany` before any annotation walk, so `links_on` and
  `annotations_on` cannot be driven into unbounded work;
  `tests/document.rs#annotation_lists_are_capped_at_4096_entries` pins both
  readers.

## [1.23.0] — 2026-12-16

### Added
- **Measurement properties (`12.9`)**: `Measurement` and
  `Document::measurements(page)` read page and annotation `/Measure`
  dictionaries, including `/Subtype` and the rectilinear `/R` scale ratio;
  absent measures return an empty list.
- **Geospatial features (`12.10`)**: `CoordinateSystem`, `Geospatial` and
  `Document::geospatial(page)` read `/Measure` subtype `/GEO` dictionaries:
  `/Bounds`, `/GCS`/`/DCS` (`/Type`, `/EPSG`, `/WKT`), `/PDU`, `/GPTS`,
  `/LPTS` and the 12-number `/PCSM`, refusing malformed required entries and
  oversized arrays.
- **Fragment identifiers (`O`)**: `Document::fragment_destination(uri)`
  resolves `#page=<n>`, `#nameddest=<name>`, `#dest=<name>` and bare
  `#<name>` fragments (percent-decoded) through page and named-destination
  resolution, returning `None` for absent, malformed or out-of-range targets.
- **Page transparency determination (`Q`)**: `Document::page_uses_transparency(page)`
  checks page `/Group /S /Transparency`, `/ExtGState` alpha, soft masks and
  non-Normal blend modes, and `/XObject` soft masks and transparency groups;
  `alpha.pdf` and `soft-mask.pdf` are detected and opaque pages are not.

## [1.22.1] — 2026-12-16

### Fixed
- **Indirect annotation fields**: `Document::annotations_on` now resolves
  indirect `/Subtype`, `/Rect`, `/Contents` and `/F` values instead of dropping
  the contents or refusing the rectangle; `tests/document.rs#annotations_resolve_indirect_subtype_rect_contents_and_flags`
  pins all four forms.

### Performance
- **Text extraction allocation**: `extract_text_from` builds the joined text
  in one preallocated buffer instead of an intermediate `Vec` plus `join`.
  Over 100 copies of `book.pdf` allocations drop 44 300 -> 44 200 and
  `alloc_bytes` 13 042 100 -> 13 006 900 with identical output.

### Security
- **Bounded directory readers**: `/Extensions`, `/Requirements` and
  `/PieceInfo` lists above 4096 entries are refused with `Error::TooMany`;
  requirements are resolved one at a time after the length check.
  `tests/document.rs#directory_readers_refuse_more_than_4096_entries` pins all
  three caps.

## [1.22.0] — 2026-12-16

### Added
- **`pdf2 annotations` CLI**: lists every page annotation with page, object id,
  subtype, rectangle, contents and `/F` flags in text and `--json`.
- **`pdf2 attachments` CLI**: lists embedded files (name, filename,
  description, object id) and extracts one with `--extract <name>` to stdout
  or `--out <path>`, refusing missing names.
- **wasm structured metadata**: `PdfDocument::infoFields()` and
  `metadataFields()` return the trailer `/Info` and structured XMP fields as
  JavaScript objects or `null`.
- **wasm page geometry and labels**: `PdfDocument::pageBoxes(index)` returns
  the effective media, crop, trim, bleed and art boxes, and `pageLabels()`
  returns the document's page labels.

## [1.21.0] — 2026-12-16

### Added
- **Complete form field flags**: `Field::is_multiline`, `is_password`,
  `is_comb`, `is_editable`, `is_multi_select` and `max_length` read the
  remaining text and choice flags; `MutableDocument::set_field_multiline` and
  `set_field_comb` toggle the bits while preserving the others.
- **Attach embedded files (`7.11`)**: `MutableDocument::attach_file` adds a
  `/Filespec` and `/EmbeddedFile` stream to the catalog
  `/Names /EmbeddedFiles` tree through the incremental overlay, preserving
  existing attachments and refusing duplicate or empty names.
- **Write page labels (`12.4.2`)**: `PageLabelRange` and
  `MutableDocument::set_page_labels` write a sorted `/PageLabels` `/Nums`
  tree through the overlay with validation and round-trip coverage.
- **Read document parts (`14.12`)**: `DocumentPart` and
  `Document::document_parts()` read the PDF 2.0 `/DPartRoot` `/DParts`
  hierarchy with cycle and node bounds.

## [1.20.0] — 2026-12-16

### Added
- **Extensions dictionary (`7.12`)**: `DeveloperExtension` and
  `Document::extensions()` read the catalog `/Extensions` entries with
  `/BaseVersion` and `/ExtensionLevel`.
- **Document requirements (`12.11`)**: `DocumentRequirement` and
  `Document::requirements()` read the catalog `/Requirements` array.
- **Page-piece dictionaries (`14.5`)**: `PagePiece` and
  `Document::page_piece_info(index)` read a page's `/PieceInfo` application
  entries, parsing `/LastModified` with `PdfDate` and reporting the `/Private`
  object type.
- **Info dictionary write (`14.3`)**: `MutableDocument::set_info_fields`
  writes the standard `/Info` fields through the incremental overlay,
  validating dates and preserving the round trip.
- **`/ID` for new documents (`14.4`)**: `DocumentBuilder::save` emits a
  deterministic permanent identifier and a content-derived changing identifier
  in the xref stream, so `Document::identifier()` reads both from a saved new
  document.

## [1.19.0] — 2026-12-16

**Three page-geometry, associated-file and CLI listing features in one bundle.**

### Features

- **Effective page boxes** (`#326`): `PageBoxes` and `Document::page_boxes`
  resolve `/TrimBox`, `/BleedBox` and `/ArtBox` from the page and its bounded
  `/Parent` chain (64 levels), defaulting each to the crop box, alongside the
  existing effective media and crop boxes.
- **Associated files** (`#327`): `AssociatedFile` and
  `Document::associated_files` read catalog and page `/AF` file specification
  arrays into filespec id, `/UF`/`/F` name, `/Desc`, `/AFRelationship` and the
  `/EF` stream id; `associated_file_data` decodes the referenced stream.
- **CLI page boxes** (`#328`): `pdf2 pages` prints effective media, crop,
  trim, bleed and art boxes and adds `trimBox`, `bleedBox` and `artBox` arrays
  to `--json`.
- **Linearization read** (`#329`): `Linearization` and
  `Document::linearization` read `/Linearized`, `/L`, `/O`, `/E`, `/N`, `/T`
  and `/H` from the first indirect object.

All PRs passed CI; `cargo gate --full`, registry, npm, GitHub release, docs.rs
and Pages verification are recorded by `scripts/release.sh`.

## [1.18.0] — 2026-12-16

**Six document, encryption, form and annotation features in one bundle, plus
the queued performance, correctness and bounded-decode fixes.**

### Features

- **Trailer `/Info` dictionary** (`#310`): `DocumentInfo` and
  `Document::info_fields` read Title, Author, Subject, Keywords, Creator,
  Producer, CreationDate and ModDate, returning `None` when absent and
  refusing a non-dictionary; `pdf2 info` reports the fields in text and under
  `info` in `--json`.
- **Encryption `/P` permissions** (`#311`): `Encryption::permissions` stores
  the `/P` integer and `Document::permissions` returns it for encrypted
  documents (`None` when unencrypted); tested on r6 (-1), r4 (-3904) and a
  plain document.
- **Form field flags** (`#314`): `Field::is_read_only`, `is_required` and
  `is_no_export` read `/Ff` bits 1-3, and `MutableDocument::set_field_required`
  toggles bit 2 while preserving other bits. The shared flag setter now reads
  the current overlay `/Ff`, so consecutive edits do not revert earlier bits.
- **Page annotation listing** (`#315`): `Annotation` and
  `Document::annotations`/`annotations_on` return every page annotation's id,
  subtype, rect, contents and `/F` flags in `/Annots` order; `links_on` shares
  the same `/Annots` reader.
- **Trim, bleed and art boxes** (`#316`): `MutableDocument::set_page_trim_box`,
  `set_page_bleed_box` and `set_page_art_box` write four-number boxes on the
  page object using the existing page-box helper.
- **Choice `/Opt` options** (`#317`): `ChoiceOption` and `Field::choices` read
  choice option export/display strings, handling both string and
  `[export display]` entries.
- **CLI permissions** (`#319`): `pdf2 info` prints `permissions: <P>` for an
  encrypted document and emits `permissions` (integer or `null`) in `--json`.
- **XMP metadata write** (`#320`): `MutableDocument::set_metadata` attaches a
  new `/Type /Metadata /Subtype /XML` stream to the catalog through the
  overlay; reopened raw and structured metadata are pinned by test.
- **Viewer preferences** (`#321`): `ViewerPreferences` and
  `Document::viewer_preferences` read catalog `/ViewerPreferences` flags and
  name modes (`HideToolbar`, `FitWindow`, `Direction`, `PrintScaling`,
  `NonFullScreenPageMode`, `Duplex`, `PickTrayByPDFSize`), returning `None`
  when absent.
- **Output intents** (`#322`): `OutputIntent` and `Document::output_intents`
  read the catalog `/OutputIntents` array (subtype, condition identifier and
  condition, registry, info, `/DestOutputProfile` reference), and
  `output_intent_profile` decodes the ICC stream.
- **No-export field flag** (`#324`): `MutableDocument::set_field_no_export`
  toggles `/Ff` bit 3 through the overlay-preserving flag setter.

### Also included

- **Simple-font decode pass** (`#300`): one preallocated pass over shown bytes
  in `Font::decode` replaces two passes; measured on 100 `book.pdf` copies:
  `corpus.text_pages_s` 26 771 -> 28 360, allocations 51 500 -> 44 300,
  `alloc_bytes` 13 306 900 -> 13 042 100.
- **Outline `/Next` cycles** (`#301`): outline sibling walks stop at a
  repeated item id instead of expanding to the total-node ceiling.
- **XMP decode bound** (`#305`): `Document::metadata_fields` applies the 1 MiB
  XMP cap before decoding the metadata stream rather than after.
- **Crypto test initializers** (`#313`): completes the test-only `Encryption`
  constructors for the new `permissions` field.
- **Full-page rectangle clip fast path** (`#318`): Word-produced PDFs wrap
  nearly every text run in a full-page `re W* n` clip. `clip_covers_canvas`
  recognizes a single axis-aligned rectangle covering every pixel centre and
  skips allocating/intersecting a page-sized mask; the OCP MX spec page 15
  (427 clips) renders byte-identically in 0.03 s instead of 0.13 s in the
  native CLI, and the wasm demo benefits from the same renderer path.

All PRs passed CI; `cargo gate --full`, registry, npm, GitHub release, docs.rs
and Pages verification are recorded by `scripts/release.sh`.

## [1.17.0] — 2026-12-15

**Nine document-model, editing and forms features in one release.**

The 1.17.0 feature bundle (one feature per pull request):

### Features

- **Page labels** (`#298`): `Document::page_labels()` walks the bounded
  `/PageLabels` number tree and formats decimal, upper/lower Roman and
  upper/lower letter styles with prefix and `/St`; `pdf2 pages` prints the
  label in text and adds a `label` field (or `null`) to `--json`.
- **Form default values** (`#299`): `MutableDocument::set_default(name, value)`
  writes `/DV` for text, choice and button fields (button states checked
  against `/AP /N`) without touching `/V` or appearances.
- **Page removal** (`#302`): `MutableDocument::remove_page(index)` removes a
  page from its parent `/Kids`, decrements `/Count` up the `/Parent` chain
  with a 64-level bound, and writes a deletion row on incremental save.
- **Embedded file data** (`#303`): `Document::embedded_file_data` resolves a
  Filespec `/EF` `/F` (or `/UF`) stream through decryption and filters.
- **Named destinations** (`#304`): `Document::named_destinations()` lists and
  resolves sorted entries from both the catalog `/Dests` dictionary and the
  `/Names /Dests` name tree.
- **Document identifiers** (`#306`): `DocumentId` and `Document::identifier()`
  expose the trailer `/ID` permanent and changing strings.
- **Page rotation** (`#307`): `MutableDocument::set_page_rotation(index, degrees)`
  validates multiples of 90 and writes normalised `/Rotate` on the page.
- **Page box editing** (`#308`): `MutableDocument::set_page_media_box` and
  `set_page_crop_box` write the four-number box arrays on the page object.
- **Read-only field flag** (`#309`): `MutableDocument::set_field_read_only`
  toggles `/Ff` bit 1 while preserving all other field flags.

All feature PRs passed their own CI gate; `cargo gate --full` on the bundle
and every registry/npm/GitHub release/docs.rs verification are recorded by
`scripts/release.sh`.

## [1.16.0] — 2026-12-15

**1.16.0 bundles six feature PRs: complete form appearances, PDF dates, structured XMP reads and `pdf2 info` metadata reporting.**

This is the Features window of the 11:05–15:00 train (see
`docs/RELEASE-STRATEGY.md` and `docs/RELEASE-1.16-PLAN.md`). Each feature
merged as its own pull request; the release carries the set.

### Added

- **Multi-line text-field appearances** (#291): `regenerate_text_appearance`
  now handles `/Ff` bit 12, splitting on newlines and wrapping words (and
  over-long words) to the widget width, with 1.2× font leading and per-line
  quadding in the generated `/AP /N` Form XObject. Fixture field `Notes`;
  stream and render pixel tests.
- **Comb text-field appearances** (#292): `/Ff` bit 24 with `/MaxLen` places up
  to `/MaxLen` characters centred in equal cells. Fixture field `Code`;
  per-character stream and render pixel tests.
- **Choice-field appearances** (#293): `Ch` fields draw the selected `/Opt`
  display string (string or `[export display]` entries), or the editable combo
  value; unmatched non-editable choices keep the `/NeedAppearances` hand-off.
  Fixture field `Choice`; stream and render pixel tests.
- **`PdfDate`** (#294): public parse/format for PDF date strings with optional
  `D:` prefix and omitted fields, UTC/offset/local forms and validation.
- **Structured XMP metadata** (#295): `Document::metadata_fields` and public
  `XmpMetadata` read title, first creator, description, producer and
  create/modify dates from element and attribute forms, bounded at 1 MiB.
- **`pdf2 info` XMP reporting** (#296): plain output prints the structured
  fields when present and `--json` adds an `xmp` object (or `null`), without
  changing the existing fields.

Ledger rows for `12.7`, `7.9` and `14.3` updated; objective histogram matches.
`cargo gate --full` passes; each feature PR passed all CI checks.

## [1.15.4] — 2026-12-15

**Composite text extraction preallocates its buffers, cutting allocations and buffer growth across large-font pages.**

This is an additional Performance patch after the `1.15.3` security window
(the Features slot had no new feature ready; see `docs/RELEASE-STRATEGY.md`).
Existing output and API are unchanged.

### Performance

- **Preallocated composite extraction buffers** (`src/content.rs`):
  `Font::pieces` and `Font::decode` started composite `String`/`Vec` buffers
  empty and grew them per code. The code count is bounded by
  `bytes.len() / narrowest_code_width`, known from the CMap before the loop,
  so `text` is now allocated with `bytes.len()` and `pieces` with that code
  estimate. Measured with `pdf2-bench` over 100 copies of
  `corpus/tier-a/ArabicCIDTrueType.pdf` (5 runs): `corpus.allocations`
  254 100 -> 253 700 (-400) and `corpus.alloc_bytes` 22 064 000 -> 22 063 200
  (-800). The content unit tests and `cargo gate --full` pass; gated benchmark
  metrics stay within tolerance.

## [1.15.3] — 2026-12-15

**Recursive `/SMask` groups are bounded by a depth cap rather than recursing until the stack is exhausted.**

This is the scheduled Security window closing the 1.15 cycle (see
`docs/RELEASE-STRATEGY.md` and `docs/RELEASE-1.15-PLAN.md`).

### Security

- **Recursive soft-mask resource exhaustion** (`crates/pdf2-render/src/walk.rs`):
  `apply_soft_mask` rendered a mask's `/G` form in a fresh `Walker` that kept
  the enclosing resources and reset the form-depth budget. An `/ExtGState`
  whose `/SMask /G` stream selected the same `/ExtGState` — with no `/Resources`
  of its own, so it inherited the page's — recursed without bound, allocating
  a page-sized canvas per level until stack or memory ran out.
  `MAX_SOFT_MASK_DEPTH = 8` and a `soft_mask_depth` field now bound the chain:
  transparency groups inherit the count, mask walkers increment it, and past
  the cap `apply_soft_mask` returns false so `apply_ext_gstate` reports `gs`
  instead of following the mask.
  `crates/pdf2-render/tests/ext_gstate.rs#a_recursive_soft_mask_is_reported_not_followed`
  builds the self-referential `/GS` and asserts the render completes, reports
  `gs`, and leaves the page white. `cargo gate --full` passes.

## [1.15.2] — 2026-12-15

**Indirect destination arrays now resolve for outline items, `/GoTo` links and named destinations.**

This is the Correctness window after `1.15.1` (see
`docs/RELEASE-STRATEGY.md` and `docs/RELEASE-1.15-PLAN.md`).

### Fixed

- **Destination arrays in indirect objects** (`src/navigate.rs`):
  `resolve_destination` handled direct arrays, strings and names but not a
  top-level indirect reference. An outline `/Dest 6 0 R`, a link action
  `/GoTo /D 6 0 R`, or a `/Dests` value stored as a reference therefore
  resolved to a destination with no page and kind `Unknown`. A top-level
  reference is now resolved before the destination arms; page references
  inside the array stay intact. The regression test
  `tests/document.rs#indirect_destination_arrays_resolve_for_outlines_and_links`
  pins both the outline `/Dest 6 0 R` and the link `/GoTo /D 6 0 R` resolving
  to page 0 and kind `Fit`. `cargo gate --full` passes.

## [1.15.1] — 2026-12-15

**Composite text extraction with large `/W` width tables is up to 4.4× faster.**

This is the Performance window after `1.15.0` (see `docs/RELEASE-STRATEGY.md`
and `docs/RELEASE-1.15-PLAN.md`). Existing output and API are unchanged; the
`content::` tests and `cargo gate --full` pass.

### Performance

- **Binary-searched composite widths** (`src/content.rs`): `Widths::width`
  scanned every `/W` run linearly for every glyph. `/W` runs are now sorted by
  their first CID when parsed and looked up with `partition_point` and one
  range check — O(log runs) instead of O(runs). Measured with `pdf2-bench` on
  a generated 1 000-run CID font page (20 000 glyphs, 5 runs):
  `corpus.text_pages_s` **369.8 -> 1 640.0** (4.4×). The 100-copy
  `ArabicCIDTrueType.pdf` corpus stayed within noise, as its 20 runs are small.
  The committed performance baseline is unchanged (gated metrics stay within
  tolerance).

## [1.15.0] — 2026-12-15

**Filling a single-line text field now writes a real appearance stream, so the new value draws without viewer regeneration.**

This is the Features window opening the 1.15 line (see
`docs/RELEASE-STRATEGY.md` and `docs/RELEASE-1.15-PLAN.md`), shipping F2 from
`docs/RELEASE-1.12-PLAN.md` now that the standard-14 outline faces are in.

### Added

- **Generated text-field appearances** (`MutableDocument::set_text`,
  `src/edit.rs`): a single-line `Tx` field whose inherited `/DA` and
  `/AcroForm /DR /Font` resource resolve gets a generated Form XObject
  `/AP /N` on every widget — `/BBox [0 0 w h]`, `/Resources` from `/DR`, the
  `/DA` content stream, the value encoded through the 7.9.2 string rule, and
  `/Q`-aware placement. The fill no longer sets `/NeedAppearances true` and
  clears an existing `true`; choice, multi-line, comb, auto-sized and
  missing-`/DA`/`/DR` fields keep the old hand-off under `None`, refuse under
  `Some(false)` with the field name, and honour `Some(true)` as the explicit
  hand-off.
- **Widget ids for `/Widget` references** (`src/forms.rs`): a field whose
  widgets are named by indirect `/Widget` entries now records their object
  ids, so the overlay can write `/AP` onto them.
- **Fixture and proof**: `forms-fill.pdf` gains `/DR /Font /Helv` pointing at
  Helvetica and a `/DA`-less `Bare` fallback field.
  `tests/edit.rs#a_supported_text_fill_regenerates_the_appearance_without_need_appearances`
  pins the stream contents and each hand-off branch;
  `crates/pdf2-render/tests/forms_fill.rs#the_text_fields_appearance_shows_the_new_value_after_a_fill`
  proves the reopened saved file draws dark glyph pixels in the widget
  rectangle (and none before the fill). The `12.7` ledger row and `forms.rs`
  field-tree test updated. `cargo gate --full` passes.

## [1.14.5] — 2026-12-15

**Outline trees are bounded by total node count, closing a shared-`/First` expansion in `Document::outlines`.**

This is the scheduled Security window opening the 1.15 line (see
`docs/RELEASE-STRATEGY.md` and `docs/RELEASE-1.15-PLAN.md`).

### Security

- **Outline tree resource exhaustion** (`src/navigate.rs`): sibling walks
  were capped per nesting level by `page_limit` and by depth 64, but total
  nodes were not counted. Two siblings at each level that point their `/First`
  at the same next level double the expanded item count per level — 18 levels
  produce 2^18 `OutlineItem`s from a small crafted PDF while every individual
  call stays within `page_limit`. `MAX_OUTLINE_NODES = 65_536` now counts
  every item through a shared counter in `outline_children`/`outline_item`,
  refusing with `Error::TooMany { what: "outline tree nodes" }`.
  `tests/document.rs#shared_outline_subtrees_are_refused_not_expanded` builds
  the 18-level shared tree and asserts the refusal. `cargo gate --full`
  passes.

## [1.14.4] — 2026-12-15

**String named destinations and indirect `/URI` action strings now resolve instead of producing empty actions.**

This is the Correctness slot after the out-of-band `1.14.3` security patch
(see `docs/RELEASE-STRATEGY.md`).

### Fixed

- **String destinations and indirect URI values** (`src/navigate.rs`):
  `resolve_destination` matched only name objects, so a named destination
  written as a PDF string — `/GoTo /D (Start)` or an outline `/Dest (Start)` —
  resolved to no page even when `/Dests` carried `Start`. String destinations
  now go through the same named-destination lookup as names. A `/URI` action
  whose `/URI` value is an indirect string (`/URI 8 0 R`) was reported as
  `Other("uri")`; the value is now resolved before reading its text. The
  test `tests/document.rs#link_actions_resolve_string_destinations_and_indirect_uris`
  pins both forms, and the `12.4` ledger evidence cites it. `cargo gate --full`
  passes.

## [1.14.3] — 2026-12-15

**Name tree walks are bounded by total nodes, closing a shared-child blow-up in embedded-file and named-destination lookups.**

This is an out-of-band Security patch (see `docs/RELEASE-STRATEGY.md`): the
flaw is reachable from a tiny crafted PDF through the public reader API.

### Security

- **Name tree resource exhaustion** (`src/navigate.rs`): `/Kids` recursion
  was bounded only by depth (64), not by total nodes, so a name tree whose
  every `/Kids` entry pointed at the same next object twice at 18 levels
  expanded to 2^18 nodes. `Document::embedded_files` and named-destination
  resolution (`Document::links`, `outlines`, `open_action`) could spend
  unbounded time and memory on a small file before reaching the depth limit;
  a wide `/Names` or `/Kids` array was likewise read in full first.
  `MAX_NAME_TREE_NODES = 65_536` now counts nodes, `/Names` pairs and `/Kids`
  lengths through both `name_tree_files` and `name_tree_lookup`, refusing with
  `Error::TooMany { what: "name tree nodes" }` before expanding a repeated
  subtree. `tests/document.rs#shared_name_tree_children_are_refused_not_expanded`
  builds the 18-level tree and asserts the refusal for both the embedded-files
  and named-destination walks. `cargo gate --full` passes.

## [1.14.2] — 2026-12-15

**Composite-font text extraction no longer allocates a string per glyph.**

This is the Performance slot after `1.14.1` (see
`docs/RELEASE-STRATEGY.md`); existing output is unchanged.

### Performance

- **Composite extraction allocations** (`src/content.rs`): `CodeMap::text`
  cloned the borrowed `/ToUnicode` mapping or built a one-character `String`
  for every predefined-CMap code, only for `Font::decode`/`pieces` to copy it
  into the run and drop it; the variable-code-space probe also allocated a
  string just to test whether a code mapped. `CodeMap::append_text` pushes the
  borrowed text or `char` straight into the run's `String`, and
  `CodeMap::maps` probes without building text. `cargo test -p pdf2 --lib
  content::` and the extraction tests pass; `pdf2-bench` over 100 copies of
  `corpus/tier-a/ArabicCIDTrueType.pdf` (5 runs) measured allocations
  260,900 -> 254,100 (-6,800) and `alloc_bytes` 22,082,000 -> 22,064,000
  (-18,000), with the gated benchmark within tolerance. `cargo gate --full`
  passes.

## [1.14.1] — 2026-12-15

**Link annotations with an indirect `/A` or a PDF 1.1 `/Dest` now resolve to their real action instead of `Other("none")`.**

This is the Correctness slot after `1.14.0` (see
`docs/RELEASE-STRATEGY.md`).

### Fixed

- **Indirect link actions and `/Dest`** (`src/navigate.rs`): `Document::links`
  passed the raw `/A` value to `link_action`, so an `/A 6 0 R` action
  dictionary — the form every producer writes — came back as
  `LinkAction::Other("none")`, and an annotation using the older `/Dest`
  destination array had no action at all. `/A` is now resolved through the
  object cache before parsing, and `/Dest` is read through
  `resolve_destination` when `/A` is absent (`/A` wins when both appear).
  `tests/document.rs#links_read_indirect_actions_and_dest_arrays` pins both
  forms; the `12.4` ledger row cites the new coverage. `cargo gate --full`
  passes.

## [1.14.0] — 2026-12-15

**`Document::open_action` reads the catalog's `/OpenAction`, closing the last open row of `12.3` document-level navigation.**

This is the Features window opening the 1.14 line (see
`docs/RELEASE-STRATEGY.md`).

### Added

- **`Document::open_action()`** (`src/navigate.rs`): returns
  `Option<LinkAction>` for the catalog's `/OpenAction`. A destination array
  resolves its page reference (preserved, not expanded) to `LinkAction::GoTo`;
  an action dictionary uses the link action reader (`GoTo`, `URI`, other
  actions as `Other`); a named destination given as a name or string resolves
  through `/Dests`. `None` when the key is absent or `null`; a malformed value
  is refused.
- **Plain `/Dests` dictionary and `/D` destination dictionaries**: named
  destination lookup now checks a direct `/Dests` key in addition to the
  `/Names`/`/Kids` name tree, and a dictionary value carrying `/D` resolves
  through that destination.
- `tests/document.rs#open_action_resolves_arrays_actions_and_named_destinations`
  pins the array, indirect `/GoTo` action, `/URI` action, named string
  destination and absent cases. The `12.3` ledger row and objective histogram
  record the row as shipped. `cargo gate --full` passes.

## [1.13.3] — 2026-12-15

**Structure trees are bounded by total node count, closing a shared-subtree blow-up in `Document::structure_tree`.**

This is the Security window of the release train (see
`docs/RELEASE-STRATEGY.md`).

### Fixed

- **Structure tree resource exhaustion** (`src/structure.rs`): `/K` depth was
  capped at 128 but the number of nodes was not. A structure tree whose every
  element referenced the same child twice at each of 20 levels expanded to
  2^20 `StructNode`s during `structure_tree()`, despite each PDF object being
  parsed once, and could exhaust memory or stack time on a tiny crafted file.
  `MAX_STRUCT_NODES = 65_536` now counts every element and `/K` entry through
  a shared counter; array lengths are checked before allocating children and
  `/K` arrays are borrowed instead of cloned. The regression test builds the
  20-level duplicated subtree and asserts `Error::TooMany` with
  `what: "structure tree nodes"`. `cargo gate --full` passes.

## [1.13.2] — 2026-12-15

**`/SMask /S /Alpha` soft masks are now applied through the group's alpha instead of being reported as `gs` and dropped.**

This is the Correctness window of the release train (see
`docs/RELEASE-STRATEGY.md`).

### Fixed

- **Alpha soft masks** (`crates/pdf2-render/src/walk.rs`, `canvas.rs`):
  `apply_soft_mask` accepted only `/S /Luminosity`; an `/S /Alpha` mask kept
  the `gs` note and painted the unmasked page. The mask's `/G` group now
  renders onto `Canvas::transparent`, and `ClipMask::multiply_alpha` scales
  the coverage by its accumulated alpha — the same scaling the luminosity
  path applies to a black backdrop. `soft-mask.pdf` page 2 now shows the
  magenta square only on the alpha-allowed half, reports all operators
  supported, and `crates/pdf2-render/tests/ext_gstate.rs` pins both the pixels
  and the absence of a `gs` note. Docs, fixture comment and the objective
  histogram updated; `cargo gate --full` passes.

## [1.13.1] — 2026-12-15

**RGB and RGBA Paeth PNG predictor rows decode through a chunked loop, cutting the scanned CUDA-guide page by about three percent with identical pixels.**

This is the Performance window of the release train (see
`docs/RELEASE-STRATEGY.md`).

### Performance

- **Chunked Paeth predictor** (`src/filter.rs`): PNG filter 4 walked bytes with
  index subtractions and three bounds-checked reads per byte, which was a top
  stack frame while decoding scanned RGB images. A const-generic
  `paeth_pixels::<3/4>` walks pixel chunks with the left, up and up-left
  neighbours in registers. Output bytes are identical; locally in a release
  build with thin LTO, CUDA guide page 150 measures **187.316 → 181.555 ms**
  (~3.1%) with the same pixel hash; the ngspice pages are unchanged within
  noise. Filter tests and `cargo gate --full` pass.

## [1.13.0] — 2026-12-15

**Base-14 Helvetica, Times and Courier text now draws from bundled metric-compatible outline faces instead of the 5×7 bitmap alphabet.**

This is the Features window of the release train (see
`docs/RELEASE-STRATEGY.md`).

### Added

- **Standard-14 outline faces** (`pdf2-render`): `Font::Base14` selects one of
  12 bundled, subsetted Liberation 2.1.5 faces — renamed `Pdf2Sans`,
  `Pdf2Serif` and `Pdf2Mono` under SIL OFL 1.1 for the Arimo/Tinos/Cousine
  families — from the PDF `/BaseFont` names for Helvetica, Times and Courier
  (regular, bold, italic and bold-italic, including subset prefixes and common
  aliases). The face supplies glyph shapes only; `/Widths` and `/MissingWidth`
  still drive advances, and a document with none uses the face's own metrics.
  `Symbol` and `ZapfDingbats` keep the bitmap fallback and report
  `font:base14-symbol`; unknown names keep the fallback too.
- Licence and provenance: `OFL-1.1` is allowed in `deny.toml`, the full licence
  ships in `crates/pdf2-render/src/data/liberation/LICENSE`, the notice is in
  `THIRD-PARTY-NOTICES.md` and the subset/rename recipe is beside the data.
- Golden re-bless for the fixtures with standard-14 text
  (`calibration-6.png`, `calibration-7.png`, `paths.png`); `tr-clip.pdf` now
  uses an unknown base font so its fallback-shape clipping probes stay stable.
  The wasm `check.mjs`/`demo-test.mjs` probes now expect proportional
  standard-14 advances and anti-aliased ink.

### Changed

- **Wasm size budgets**: the 12 subsetted faces add ~150 KB gzip; npm measures
  590 574 locally / 594 843 on the CI runner and the demo 730 872 / 735 744,
  so the budgets step from 454/591 KiB to 584/724 KiB with headroom.
- **Quality note**: `ShowText-ShadingPattern.pdf` moves from 21.271 to 20.303
  mean at 1×1 against the oracles' 2.000 — an improvement from the fallback,
  though Liberation's outlines are Arial-metric rather than exact Helvetica, so
  standard-14 pages remain proven by report and ink, not a pixel comparison.
  `docs/RENDERING-QUALITY.md` records the measurement.

## [1.12.3] — 2026-12-15

**A crafted `/AcroForm` field cycle can no longer overflow the stack, and a repeated field subtree is bounded.**

This is the Security window of the release train (see
`docs/RELEASE-STRATEGY.md`).

### Security

- **Form field tree bounds** (`src/forms.rs`): `collect_fields` walked `/Kids`
  with no depth limit, no cycle guard and no total-field ceiling. A file whose
  field carried `/Kids [self]` recursed until stack overflow, and a shared
  subtree referenced through several parents could multiply without bound
  even with the object limit intact. The walk now refuses deeper than
  `MAX_FORM_DEPTH` (64) or past `MAX_FORM_FIELDS` (65,536) with
  `Error::TooMany { what: "form field depth" | "form fields", limit }`.
- A generated cyclic-field document is now a regression test; it fails by
  stack overflow against the old reader and returns the named refusal now.

## [1.12.2] — 2026-12-15

**`MacRomanEncoding` now decodes its full PDF Annex D.2 table, including the upper half, and the `PDFDocEncoding` name maps through the real Table D.2.**

This is the Correctness window of the release train (see
`docs/RELEASE-STRATEGY.md`).

### Fixed

- **MacRomanEncoding upper half** (`src/encoding.rs`): a simple font with
  `/Encoding /MacRomanEncoding` previously fell back to `StandardEncoding` for
  codes above ASCII, so accented Latin letters, ligatures, punctuation and
  symbols were mapped to nothing. The full PDF Annex D.2 table is implemented,
  with its PDF-specific code points (`0xCA` space, `0xDB` currency) and the
  straight apostrophe at `0x27`.
- **`PDFDocEncoding`** used as an encoding name now maps through the
  `pdfdoc_character` Table D.2 rather than StandardEncoding, matching the
  string-encoding rule the library already uses.
- Added unit tests pinning the Mac Roman upper half, the PDF-specific codes,
  and PDFDocEncoding; the renderer's unnamed-code fallback test now uses the
  genuinely undefined `0x7F` after `0xDE` became the `fi` ligature. README,
  FEATURES and SPEC-MAP limits updated.

## [1.12.1] — 2026-12-15

**Text-page rasterisation now scans each row's four sub-scanlines in one edge pass, cutting glyph fill time on a dense page by about a tenth with identical pixels.**

This is the Performance window of the release train (see
`docs/RELEASE-STRATEGY.md`). The renderer's output is unchanged — goldens,
calibration probes and the page pixel hashes are byte-identical.

### Performance

- **One edge pass per device row** (`crates/pdf2-render/src/raster.rs`): the
  scanline filler used to walk a row's active edges four times, once per
  anti-aliasing sub-scanline. It now builds all four sub-scanline crossing
  lists in one pass and sorts each list separately, keeping every crossing
  value and ordering bit-for-bit the same. Locally in a release build with
  thin LTO: ngspice manual page 17 **6.022 → 5.290 ms** and page 6
  **4.076 → 3.610 ms**; CUDA guide pages 150 and 1 unchanged.

## [1.12.0] — 2026-12-14

**`check --profile` now covers PDF/A-1b, PDF/A-2b, PDF/A-3b and PDF/A-4, and the validator's shared object-model clauses are available for every profile name.**

This is the Features window of the release train (see
`docs/RELEASE-STRATEGY.md`). The profile family shares one implementation in
`crates/pdf2-cli/src/validate.rs`: header version and byte-zero/binary-comment
rules, encryption refusal, trailer `/ID`, `/OutputIntents`, XMP
`pdfaid:part`/`pdfaid:conformance` identification, embedded fonts and the
PostScript XObject ban.

### Added

- **`pdf2 check --profile pdfa-1b`** (ISO 19005-1) with the PDF/A-1 header
  range (`%PDF-1.0`–`1.4`) and `pdfaid:part` 1 identification.
- **`pdf2 check --profile pdfa-3b`** (ISO 19005-3) with the PDF 1.7 header
  range and `pdfaid:part` 3 identification; attachments are not forbidden.
- **`cargo xtask verapdf-agreement --profile <name>`** selects the veraPDF
  flavour (`1b`, `2b`, `3b`, `4`) and passes a `{flavour}` placeholder through
  `VERAPDF_CMD`, so the scheduled corpus agreement can run for the expanded
  profile family.
- `--profile`'s unknown-name error now lists all four supported profiles, and
  the CLI help names them.

The full XMP metadata model and colour-space clauses remain recorded in
`docs/plans/validation.md`; F1/F2 and that remainder are the next Features
window.

## [1.11.0] — 2026-12-14

**The renderer and decoder stop repeating work: decoded images are cached in
resolution tiers, the hot paths are algorithmic arithmetic and scratch reuse
instead of per-pixel allocations, and page 150 of the CUDA guide renders from
1 047 ms to 498 ms in the live demo, with revisits and zoom steps at 9–39 ms
instead of 1 045–1 150 ms.**

This is the performance window of the release train (see
`docs/RELEASE-STRATEGY.md`); rendered pixels on the measured pages are
byte-identical to 1.10.0, and the golden and oracle gates agree.

### Added

- **A decoded-image cache with resolution tiers** (`pdf2-render`):
  `ImageCache` / `SharedImageCache` and `render_page_number_cached`, plus
  `render_page_traced_cached` / `render_page_number_traced_cached` so a viewer
  can build a text layer without decoding the page's images again. A miss
  decodes at the device box the render reads, a held grid serves later renders
  until the next zoom would magnify it past `CACHE_TIER_HYSTERESIS` (1.5×),
  and every decode looks `CACHE_TIER_AHEAD` (1.5×) past its box so the next
  zoom step is a hit. The ladder is capped at `IMAGE_CACHE_MAX_DIM` (2 048) and
  the image's own resolution, and the cache is bounded by a 48 MiB LRU budget
  (`IMAGE_CACHE_BUDGET_BYTES`). Images below `IMAGE_CACHE_MIN_DIM` (1 024)
  device pixels keep the streaming path.
- **The wasm demo's `PdfDocument` uses the cache** for rendering and for its
  `glyphs()` / `glyphTexts()` text layer, and memoizes the glyphs per page;
  previously each text-layer call ran a second uncached render of the page.
- **The rarer file-format paths** stay on the `no_std` path while `std` builds
  decode zlib-wrapped Flate with `fdeflate` (the first new library dependency
  since the four declared at 1.10.0; it is optional behind `std`, and the
  output is asserted equal to `miniz_oxide`'s by the filter tests on both).

### Performance

- **Image decode, native** (release, page pixel hashes unchanged):
  CUDA guide page 1 8.19 → 5.00 ms, page 24 scan 289.6 → 70.5 ms, page 150
  scan 888.6 → 188.3 ms (4.7×); ngspice manual page 6 11.66 → 4.23 ms, page 17
  13.34 → 5.68 ms; xfs structure page 30 14.70 → 9.07 ms.
- **Streaming image decode**: the box downsample uses a separable mapping
  (precomputed column runs and flat per-component sums, no per-pixel float
  gathers into a cell array), row filters are shared between whole-image and
  streaming paths with per-pixel chunks, TIFF Predictor 2 single-component rows
  are undone with an 8-byte SWAR prefix, and streaming rows are consumed
  through a cursor instead of `Vec::to_vec`/`drain`; `std` inflates with
  `fdeflate` and its SIMD Adler32.
- **Caches in the hot path**: the `/Pages` walk is cached on `Document`
  (`page(149)` 0.56 ms → 0.7 µs, `page_count()` 0.95 ms → 0.02 ms on the
  770-page guide); loaded fonts are cached per walker by font object id (a
  page naming one font 107 times no longer re-decodes and re-parses it 107
  times); glyph outlines are `Rc<Glyph>` instead of deep-cloned per drawn
  letter.
- **Rasteriser and canvas**: one `FillScratch` reused across every fill instead
  of allocating edges, row buckets, crossings, spans and coverage per glyph;
  small paths skip the per-row edge-bucket table; scanline crossings use an
  insertion sort with precomputed edge bounds; `ClipMask` coverage is
  copy-on-write `Rc<Vec<u8>>` (O(1) `q`/`Q`), its row writes avoid per-pixel
  bounds/index work, `clip_mask` uses one span scratch and writes coverage
  directly, `Canvas::new` fills by chunks, and opaque Normal blends write the
  source directly instead of round-tripping six f64 conversions.
- **Live demo, CUDA guide page 150** (headless Chromium, same viewport):
  first visit 1 047 → 498 ms (509 ms wall including the text layer and
  minimap); revisit 1 045 → 9 ms; zoom 150 % / 200 % / 300 %
  1 045 / 1 075 / 1 150 ms → 10 / 17 / 39 ms. The 1.10.0 renderer had no
  cache, and the demo paid two more uncached renders to build its text layer.
- **Builds**: `[profile.release]` uses `lto = "thin"` and `panic = "abort"`
  (measured against the benchmark gate: fat LTO regressed
  `fixtures.render_pages_s` 18 %, single codegen unit regressed
  `stream-1mb.read_mb_s` 14 %); `wasm-opt -O` runs in the wasm package and demo
  deploy jobs. The wasm size budgets step with the runner's measurements
  (browser 220 → 225 KiB, WASI 232 → 238 KiB, npm 446 → 454 KiB, demo
  586 → 591 KiB), with local and runner numbers recorded in
  `docs/PERFORMANCE.md`.
- **A 37th fixture, `big-image.pdf`**, gates the image-decode path in
  `pdf2-bench`; the recorded baseline moves for that fixture's allocations and
  render time only.

### Fixed

- **The demo deploy installs `binaryen`**: `wasm-opt -O` arrived in the CI
  `wasm package` job but not in `pages.yml`, so the deploy after the wasm
  change failed and the published demo stayed on the previous build.

## [1.10.0] — 2026-12-13

**The document model, the tagged structure tree, and a hardening pass over every untrusted-input path.**
Since 1.9.0 a page that used to lose its figure or a ligature now draws it, a damaged file is repaired instead of
refused, and the whole library has been through a security review: thirteen panic, unbounded-recursion and
budget-bypassing DoS paths closed. The reader grew the model a viewer needs — outlines, destinations, links and
embedded files — and the tagged-PDF structure tree, optional-content layers and PDF/A-4 all landed.

### Added

- **The reader's document model** (rank 4): `outlines()`, `links()`, `links_on()` and `embedded_files()` walk
  the bookmark tree, link annotations and the name tree; destinations resolve to a page index. Backed by
  `src/navigate.rs` and `Page::annotations`, proven against the corpus.
- **A damaged file is repaired, not refused** (objective 5): a scan rebuilds the cross-reference and trailer when
  the xref is unusable, a missing `%%EOF` is tolerated, and a page-tree cycle is skipped rather than aborting.
  `Document::repaired()` reports that a rebuild happened; `tests/robustness.rs` pins each case.
- **Optional content layers** (rank 7): the `/OCProperties` default configuration is parsed and a marked-content
  sequence tagged `/OC` paints only when every named layer is visible; `tests/layers.rs` and the oracle gate
  cover it.
- **The tagged-PDF structure tree** (objective 9): `structure_tree()` models `/StructTreeRoot`, its nodes and
  `/K` children, with `/Artifact` marked content excluded from `text()`.
- **PDF/A-4 conformance** (objective 10): `check --profile pdfa-4` validates the ISO 19005-4 file-structure
  clauses — the `%PDF-2.n` header, the `/ID` trailer, the `/Info` and XMP identification rules — sharing the
  veraPDF-corpus agreement gate with PDF/A-2b.
- **`pdf2 render <file>`**: a CLI subcommand that rasterises one page (`--page`, `--scale`) to a PNG, reporting
  what the renderer could not draw on stderr rather than dropping it.
- **Five more vertical CMap variants** via `usecmap` inheritance, and the `TJ` kerning / ligature / `/Artifact`
  extraction items of objective 1 were already complete under 1.9.0.

### Fixed

- **An image XObject's own `/SMask` is applied** (rank: the `1961580_proforma` logo): a logo drawn on a black
  background instead of transparent was painting without its soft mask; `Image` now decodes the image-level mask
  into per-sample alpha and multiplies it into the paint coverage.
- **A ligature the encoding does not name** (the CV "Profile" → "Pro le"): a TrueType font with a Mac Roman
  `cmap` where a code (the `fi` ligature) is outside the PDF encoding's named range was dropped because
  `encoding.character(code)?` short-circuited before the `cmap` was consulted; the `cmap` is now reached.
- **Plain marked content is drawn in place** (the CV colour bricks): a `/P` sequence is not a `/Group`, so it was
  being isolated into an offscreen transparency group that dropped a `/ca 0`; only a `/Group` dictionary now takes
  that path, so a transparent fill hides its shapes.
- **An image whose `/ColorSpace` is a `/CalRGB` array** renders instead of being reported as an unsupported
  `Do`; the array families (`/CalRGB`, `/CalGray`, the device spaces) resolve to their channel count.
- **XMP identification in attribute form**: `check --profile pdfa-*` now matches `pdfaid:part="2"` as well as the
  element form, so the whole veraPDF 2b/4 corpus agrees case by case.
- **A `/Predictor 1` (plain Flate) image is streamed row by row**: the row-streaming contract delivered the whole
  image as one row, so a downsampled image accumulated only its top row and the body rendered blank.

### Security

A four-way review of the untrusted-input surface (parser/xref, filters/fax, crypto, render interpreter) found no
memory corruption — the crate is `#![forbid(unsafe_code)]` — but thirteen logic-DoS paths, all closed:

- **Panics**: the xref-rebuild scan underflowed on a leading digit run (`999 obj`).
- **Unbounded recursion**: a cyclic `/ObjStm`, a cyclic structure-tree `/K`, nested `/Group` marked content,
  Type-4 calculator `{` nesting and a Type-3 stitching self-reference each recursed without a depth bound.
- **Budget-bypassing allocation**: fax `/Columns`, the PNG predictor row width, the LZW output, the page canvas
  (a huge `/MediaBox`), the `fill_polygons` coverage (a huge path coordinate) and the CID `/W` count each
  allocated past the decode/object limits from a small input.

Each is now a refusal — a depth counter, a semantic bound or a canvas/path clamp — with a regression test that
fails against the old code. Crypto was clean.

### Performance

- **An image is decoded at the resolution it is drawn in**, and the downsampled decode is streamed and stored as
  bytes rather than `f64` colours — a scanned page that decoded 29 M pixels to draw 500 k now decodes ~24× less,
  which matters most in wasm where every byte is a host-call copy.
- **The active-edge table** scans only the edges a row's sub-scanlines reach instead of every edge per row, and
  the PNG predictor hoists its per-row filter out of the byte loop.

## [1.9.0] — 2026-12-13

**The renderer draws the page, not a sketch of it, and the checker says whether the file is conformant.**
Since 1.8.0 the rendering ledger closed: painting completeness, CJK text, ICC colour management, PDF/A
validation and the editing/fill half all shipped under this version line. The headline is that a page that
used to render a grey box now renders the shading, a CJK document now extracts its text, and `check
--profile pdfa-2b` reports conformance against ISO 19005-2 instead of only structural facts.

### Added

- **Mesh shadings** (`/ShadingType` 4–7) — Gouraud-shaded triangles and the free-form Gouraud/lattice
  patches, decoded by `crates/pdf2-render/src/mesh.rs` and pinned by `tests/mesh_shading.rs`. A function-based
  or interpolated shading page that used to render a grey box now draws the gradient.
- **Transparency groups** (11.6.6) — a group is composited onto the page with its own opacity and blend,
  including a `/K` true group, instead of being dropped; `tests/transparency.rs` and the oracle gate cover it.
- **16-bits-per-component images** (8.9.5.2) and the `/Mask` stencil image (8.9.6.3); a simple font's `/K`
  kern pairs (9.2.4) and a `/WMode 1` composite font written vertically (9.7.4.2).
- **43 predefined CMap variants** across the Adobe-Japan1, Adobe-GB1, Adobe-CNS1 and Adobe-Korea1
  collections (rank 5), each vendored from the BSD-3-Clause Adobe resources and reproduced by
  `cargo xtask cmaps`. A CJK document that used to extract nothing now extracts its text; the corpus CJK
  sample reads `日本語テスト`. The shipped data is measured against the wasm size budget.
- **ICC colour management** behind the non-default `icc` feature (`dep:moxcms`): an `/ICCBased` colour space
  is converted through the profile it names. A default `/DeviceCMYK` profile remains a separate licence and
  size decision, recorded in `docs/RENDERING-QUALITY.md`.
- **`check --profile pdfa-2b`** validates PDF/A-2b (ISO 19005-2): the header binary comment, the trailer
  `/ID`, embedded fonts, the `/OutputIntents` colour policy, and the ban on encryption and PostScript
  XObjects — gated case-by-case against the veraPDF corpus in CI (`cargo xtask verapdf-agreement`).
- **Forms filling and annotation authoring** (rank 12): `set_text`/`set_button` write `/V` and `/AS` through
  the overlay model, proven by `tests/forms_fill.rs` (round trip through `save_incremental`, the button
  `/AS` pixel, the four refusals).

### Changed

- **`text()` drops `/Artifact`-marked content** — a sequence whose tag is `/Artifact` (14.8.2.2.2) now
  contributes no characters while still moving the pen, so a running header, page number or OCR overlay is
  no longer copied as text. `/ToUnicode` targets of several characters are read whole, so a ligature code
  extracts `ffi` rather than one character.
- **A single-point CFF contour no longer merges into the next contour**, which had drawn a stray diagonal
  slash through the glyph (the demo's CID-keyed CFF page). `OutlineBuilder::finish_contour` now clears the
  current contour unconditionally.
- **The demo cache-busts the wasm binary**, not just the module import, so a deploy's renderer fix reaches a
  returning visitor instead of being masked by a cached `pdf2_wasm_bg.wasm`.

### Performance

- **`pdf2-bench` times a 200-page document page by page** (`pages-200.render_pages_s` ≈ 2 400 pages/s),
  gated in `docs/performance-baseline.json`; function-based shading and rasterisation were corrected and
  sped up.

Every crate moves with the group ([ADR 0009](docs/adr/0009-one-version-per-group.md)).

## [1.8.0] — 2026-11-18

**A search hit carries the rectangle of the characters it matched, not the box of the line they sit
on.** `Document::search_matches` returns a `SearchMatch` per hit with the match's own `bounds` and
its `start`/`end` character offsets beside the line's box, derived from the advances the document
states — the same `/Widths` the renderer already honoured. `SearchHit`, `PageHits` and
`Document::search` are unchanged, so this is a minor release.

### Added

- **`Document::search_matches`**, returning `PageMatches`/`SearchMatch` — `text`, the line's box, the
  match's box, and the offsets the match occupies in the line's text. On the text sample a hit on
  "fourth line" reports a box 36 units wide starting 63 units into the line, where the line's own box
  spans all of it. A one-character hit is a one-advance box.
- **`PdfDocument::searchMatches`** in the wasm binding, six numbers per match — `x0, y0, x1, y1, start,
  end` — beside `search`'s rows, which keep their shape so no existing caller reads the wrong number.
- The demo's find mark is now the glyphs at the hit's offsets instead of a hand mapping of text onto
  painted lines, and on an embedded font — where the paint follows the document's widths — the library's
  box and the painted word agree to **0.01 px**.

### Changed

- **A line box's width now uses the widths the document states.** For a simple font the extractor reads
  `/Widths` (with the descriptor's `/MissingWidth`) and advances each character by it, instead of
  estimating `0.5 em` per character. `TextSpan::bounds` and `SearchHit::bounds` are line boxes, so a page
  whose font declares widths reports a **narrower** box afterwards — the text sample, which declares
  none, still uses the documented `0.5 em` estimate. Nothing in the API's shape changed; the numbers did,
  which is why this is a minor release and not a patch.
- Search is a little cheaper on a page whose font states widths: the positions come from a table lookup
  rather than an estimate, and `search` alone still takes the fast path that skips them.

Every crate moves with the group ([ADR 0009](docs/adr/0009-one-version-per-group.md)).

## [1.7.3] — 2026-11-18

**The find box's arrows navigate.** Next and previous moved from the first hit every time, because
`runFind` zeroed the index before applying the step: the first press looked right by coincidence and the
wrap and the step back did nothing. A press is now a move within the current result — wrap included — and
a new needle still starts at its first hit. And a needle whose matches share a line marks them
separately: a line can only supply as many occurrences as its text holds.

### Fixed

- **Next/previous step through every match and wrap** — for "s" on the text sample the counter now reads
  `1 / 2`, `2 / 2`, `1 / 2` with the mark moving each time, where it used to be `1 / 2`, `2 / 2`,
  `2 / 2`; previous at the first hit lands on the last. A one-match needle holds `1 / 1` under both.
- **Two matches of one needle mark two different words** — "ou" used to resolve both hits to the same
  line, clamping the second occurrence to the first's glyphs; the marks are now 76 px apart, on
  `spaced out` and `fourth line`. The rule is that a line only gives the occurrences its text holds,
  which is what the 14 px disagreement between the extractor's line box and the painted baseline needed.
- **The mark scrolls into view when stepping**, which the suite now asserts at a larger zoom.

Every crate moves with the group ([ADR 0009](docs/adr/0009-one-version-per-group.md)); only the demo
changed, so this is a patch.

## [1.7.2] — 2026-11-18

**The find mark lands on the word.** A `SearchHit` carries its *line's* box
(`src/content.rs`), so the demo's mark covered the whole line: for "line" on `text.pdf` it ran
143.0..258.5 px while the painted word sat at 241.0..297.0 — 98 px early and 38.5 px short. The hit's
text is now mapped onto the page's painted glyphs and drawn through the same welded-cell overlay as
the selection, so the mark covers the word itself.

### Fixed

- **A search hit highlights the word it found, not the line around it** — `paintHits` builds the mark
  from the renderer's glyph cells, welding the matched characters into one rectangle per run and
  painting it as an inverted `<i class="find">` in the selection overlay. Measured by
  `demo-test.mjs`: the mark now spans 241.0..297.0 against ink at 241.0..295.0, on `text.pdf` and on
  `book.pdf`'s embedded serif alike (151.0..182.0 against 150.8..182.6).

### Changed

- The find mark moved out of the text layer into the overlay, so the two painters clear only their own
  marks: a selection change no longer wipes a find mark, nor a find a selection.
- **A hit's text is matched to a line by text first, position second**: the extractor and the renderer
  disagree about where a line sits on `text.pdf` (14 px on "fourth line", exactly on the one above), so
  matching by vertical overlap alone missed and fell back to the line box.
- **A zoom keeps the find result**: the hit list belongs to the needle rather than the page, the mark is
  repainted by the render path, and its scale is derived at paint time instead of remembered.

Every crate moves with the group ([ADR 0009](docs/adr/0009-one-version-per-group.md)); only the demo
changed, so this is a patch.

## [1.7.1] — 2026-11-18

**The selection looks like a selection.** The previous release put the highlight on the painted
glyphs; this one throws away the browser's own `::selection` rectangles and draws the highlight
from the same cells the layer positions. The reason is measurable: for a 14.0 px cell the browser
painted 4.6 px of highlight over an `"l"` and 14.9 px over an `"H"` -- its own font's advances --
and 24.0 px of height against the cell's 21.0, so a run of selected characters read as separate
boxes with slivers instead of one band.

### Changed

- **The highlight inverts the page** rather than tinting it: a white overlay in
  `mix-blend-mode: difference` turns the selected area into the negative of what is under it, with
  `isolation: isolate` on the page box so the blend cannot reach the page behind it.
- **Adjacent characters share one rectangle**: the overlay welds the cells it covers per line, so
  a six-character word is one 84.0 px band from the first cell's left edge to the last one's right,
  instead of six boxes with gaps.
- **High contrast still reads**: `forced-colors` discards an author's blend, so the overlay paints
  the system `Highlight` colour there instead of relying on `difference`.

### Fixed

- **A selection no longer looks like a serif-font highlight over monospaced text.** `demo-test.mjs`
  measures the new behaviour: the highlight is `255 −` the canvas pixel within 2 levels on both ink
  and background in the same cell, the canvas raster is unchanged by a selection, and the overlay
  disappears when the selection is cleared, the page changes or another document is opened. Copying
  is untouched -- the native selection is still what the copy button reads.

Every crate moves with the group ([ADR 0009](docs/adr/0009-one-version-per-group.md)); only the demo
changed, so this is a patch.

## [1.7.0] — 2026-11-18

**Selection lands on the paint.** The demo's invisible text layer was built from the
extractor's line boxes and then scaled into them, so a selection could miss the glyphs it
covered: on a base-14 page — where the renderer substitutes its 5×7 alphabet and every
letter advances 6/9 em — the extractor's box is **147 px against 194 px of paint**, a ratio
of 0.758, and the browser's proportional font then drifted inside what was left. The layer
is now built from what the renderer actually painted: one positioned span per glyph, no
scaling, and the browser can substitute whatever font it likes. Recording what it painted
costs **+1 015 gzip** on the browser module, **+1 097** on the WASI binary, **+5 561** on the
npm bundle and **+3 262** on the demo bundle, so all four budgets move with it
(170 / 193 / 388 / 528 KiB) — the numbers and the reason are in
[docs/PERFORMANCE.md](docs/PERFORMANCE.md).

### Added

- `pdf2_render::GlyphBox { text, x, y, advance, size }` and `pdf2_render::TracedPage`,
  returned by `render_page_traced` / `render_page_number_traced`: every glyph the walker
  painted, in page space, with the advance it moved by and the size it was drawn at. The
  raster is byte-identical to `render_page`'s — the trace only records.
- `Font::character(code)`: the character a code stands for in that font's encoding.
- `PdfDocument.glyphs(page)` / `glyphTexts(page)` in the wasm binding, a `Float64Array` of
  `[x, y, advance, size]` with the characters parallel to it — the same shape as
  `spans`/`spanTexts`, because the engine costs kilobytes in the bundle.
- The demo's text layer is one span per painted glyph, cached per page, so zooming no longer
  re-renders the page to rebuild it; a drag across a line still copies the line.

### Fixed

- **A selection over painted text could cover less than the glyphs it crossed** — reported
  as "shows hello with all letters of equal width, but during selection selected boxes take
  less space, like for serif font". `demo-test.mjs` now measures it: a word's ink sits
  inside its selection rectangle on both the base-14 sample (143.0–220.0 px inside
  143.0–227.0) and the embedded serif (151.0–182.0 inside 150.8–184.8), and no span carries
  a transform.

Every crate moves with the group: `pdf2`'s own sources did not change this release, and it
carries the number because the group does ([ADR 0009](docs/adr/0009-one-version-per-group.md)).

## [1.6.0] — 2026-11-18

**Editing an opened document.** `MutableDocument` overlays a `Document` and saves
*incrementally*: the saved file begins with the original bytes, carries a `/Prev` chain,
keeps the first `/ID` string, and appends only what changed
([ADR 0006](docs/adr/0006-editing-mutation-model.md), [plan](docs/plans/editing.md)).
An opened file is never modified, so a reader can keep using it and a signature over the
original stays valid. Deletions are free rows rather than byte edits, an encrypted base is
appended to *encrypted* (RC4, AES-128 and AES-256), and a save that would write more
objects than the document's `object_limit` is refused before it produces a byte.

### Changed

- **One version for the whole shipped group** ([ADR 0009](docs/adr/0009-one-version-per-group.md)):
  `pdf2`, `pdf2-render`, `pdf2-cli` and the `pdf2-wasm` crate and npm package now carry the
  same number, bumped together. `[workspace.package] version` is the only Rust copy and
  `cargo run -q -p xtask -- versions` — a gate step — fails when `package.json`, the
  CHANGELOG heading or any shipped crate disagrees. `pdf2-wasm` (crate and npm) moves 1.4.0 →
  1.6.0 to rejoin the line. Its binding's API is unchanged, and this release's library work is
  library-only — the wasm surface does not expose editing — so the republished package is a
  number catch-up that bundles the 1.6.0 library, not a new feature for web users.

### Added

- `MutableDocument`: `new`, `base`, `changes`, `deleted`, `next_object`, `get_object`,
  `set_object`, `add_object`, `delete_object`, `pages`/`page_count`/`page`, `add_page`
  and `save_incremental`.
- `Dictionary::remove` — an edit that drops a reference cannot write `null` for "absent",
  because a reader distinguishes a missing key from an explicit one.
- `Encryption::encrypt_string_at`/`encrypt_stream_at`/`encrypt_object_at`, the mirror of
  the decrypt trio, so an update to a protected file is written with the same handler.

### Fixed

- **A `/JBIG2Decode` image that states `/Decode [1 0]` drew as its negative** — the
  array remaps the samples before the colour space sees them (`8.9.5.2`), and the
  CCITT and DCT paths had always applied it while the JBIG2 path did not: a 1-bit scan
  said "1 is black" and the page came out white-on-black. `crates/pdf2-render/tests/jbig2.rs`
  patches the corpus page's dictionary in place and asserts the inversion
  (`148 650` black against `10 950`).

## [1.5.0] — 2026-11-17

**The image decoders arrive, and the one that disagreed was ours.** `/JPXDecode` and
`/JBIG2Decode` draw — each behind a cargo feature that is off by default, because
together they cost 140 747 gzip bytes on a wasm bundle most pages never ask for
([ADR 0007](docs/adr/0007-decoder-features.md)). `/TilingType` 1 and 3 stop being a
recorded question and snap to the device grid. And a chapter of the previous release's
notes gets corrected: the JBIG2 pages that "sit 31.261 mean from the engines" were
sitting there because of **this renderer's** row stride, found with an independent
reference raster, not because of the decoder.

### Rendering

- **`/JPXDecode` draws, behind a feature** (`7.4.9`): JPEG 2000 images through
  `hayro-jpeg2000` 0.5.0. The codestream header decides the width, height, colour
  space and depth — `/ColorSpace` is optional for a JPX image and `/BitsPerComponent`
  is ignored — and its size is checked against the decode budget **before** a pixel is
  decoded. Grey, RGB and CMYK map onto the renderer's own spaces; an alpha channel, an
  `Icc` space and an unnamed one are refused by name. `bug_jpx.pdf` draws, and it
  joins the oracle case list: within tolerance, and **poppler segfaults on it**, so
  mupdf and Ghostscript are its engines.
- **`/JBIG2Decode` rows were misaligned, and the fix closes a 31.261 mean gap**: the
  sink packed decoded pixels as one continuous bit stream where a 1-bit PDF image is
  row-aligned to a byte, so a 399-pixel row (50 bytes with one padding bit) drifted one
  bit per row and the final row read as black. Every `/JBIG2Decode` image whose width is
  not a multiple of eight was affected. pdfium's expected raster — committed under
  `corpus/reference/` with its licence — is what identified it: our render differed from
  it by 19 553 pixels while `hayro-jbig2`'s own output matched it exactly. Both pdf.js
  corpus pages now join the oracle gate at **0.243040 mean against an engines' spread of
  0.326558**, closer to the engines than they are to each other.
- **`/TilingType` 1 and 3 snap to the device grid** (`8.7.3.1`): the clause's type 1
  wants constant spacing with up to a pixel of cell distortion and type 3 wants the same
  with more distortion for speed, so each cell's device origin is rounded to a whole
  pixel; type 2 keeps the exact pattern-space lattice, which is its bargain. The old note
  said no fixture could measure the difference — wrong, once the render scale is a knob:
  `tests/fixtures/tiling-type.pdf` renders a 2-unit lattice at 1.25 px/pt and device
  pixel 2 is white on the type-1 page against half covered on the type-2 page.
- **`/JBIG2Decode` draws, behind a feature** (`7.4.7`): bi-level scans through
  `hayro-jbig2` 0.4.0, including `/DecodeParms /JBIG2Globals` — a separate stream whose
  segments have to be decoded first. The sink writes 1-bit rows with **1 for white**,
  which is the sense a `/DeviceGray` sample needs; the two pdf.js pages decode to
  identical rasters, 11 315 ink on 148 285 white. They do **not** join the oracle: our
  raster sits 31.261 mean from the engines (13.53 % of pixels over), identically for
  the inline and globals encodings, so the gap is in the decoder and is recorded in
  `docs/RENDERING-QUALITY.md` rather than gated.

### Fixed

- **`/JBIG2Decode` images were misaligned by one bit per row** — the 31.261 mean this
  release's predecessor recorded against poppler, mupdf and Ghostscript was ours, not
  the decoder's: the sink packed decoded pixels as one continuous bit stream while a
  1-bit PDF image is row-aligned to a byte, so a 399-pixel row drifted a bit further
  each row and the last, unwritten row read as black. Every `/JBIG2Decode` image whose
  width is not a multiple of eight was affected. pdfium's expected raster — committed
  under `corpus/reference/` with its licence — proved it: our render differed from it
  by 19 553 pixels while `hayro-jbig2`'s own output matched to the pixel. Both pdf.js
  pages now join the oracle gate at a **0.243040 mean against the engines' 0.326558
  spread**, closer to them than they are to each other.
- **The oracle wrote a summary with no rows**, so no per-case mean was ever printed
  and an AA ceiling could only be guessed at. The writer looped over the calibrate-only
  vector; it now summarises every measured case.

### Compatibility

- **Both decoders are non-default features** (`jpx`, `jbig2`), per
  [ADR 0007](docs/adr/0007-decoder-features.md): +77 523 and +64 145 gzip, measured on
  the 1.4.0 tree, so the npm bundle keeps its 364 KiB budget (365 734) and cannot
  decode either. A caller that needs them enables the feature; the demo site ships a
  second, decoder-enabled artefact with its own 505 KiB budget (506 481).
  `pdf2-oracle` turns them on through its own `decoders` feature, which keeps
  `cargo test --workspace` on the lean build.

## [1.4.0] — 2026-11-17

**The renderer finishes the painting vocabulary it started in 1.3.** Three of the plans
`docs/DEFERRED.md` had written down land as code: patterns now tile a fill instead of being
ignored, an image's `/Mask` colour key hides the samples it names, and `Tr` modes 4–7 clip to
the glyph outlines. Each is proved by a committed fixture with pixel arithmetic, and the corpus
page that needs two of them at once — `colorkeymask.pdf` — paints its cell *and* passes the
oracle comparison, so the work is measured against the engines rather than asserted. The MSRV
work of the previous rounds lands in the same release (below), because the toolchain that
unblocks the decoders belongs with the painting the release is about.

### Rendering

- **Tiling patterns draw** (`8.7.3`, Table 73): `/PatternType 1` cells are parsed and
  replicated over the filled path — `/BBox` clips each copy, `/XStep`/`/YStep` are the
  lattice (a zero step is reported rather than divided), `/PaintType 1` paints the cell's
  own content and `/PaintType 2` is a stencil poured with the colour `scn` gave it (a
  colour operator inside such a cell is reported, not obeyed). The cell runs with the
  **parent stream's initial graphics state** and its own `/Resources`, and `MAX_TILE_CELLS`
  bounds a lattice the clause leaves unbounded. `colorkeymask.pdf` and
  `ContentStreamCycleType3insideType3.pdf` paint their tiles where both were ignored in
  silence; `/TilingType` 1/3 device-pixel spacing is recorded as a later decision.
- **Colour-key `/Mask` hides its samples** (`8.9.6.4`): the key is tested on the raw
  samples **before** `/Decode` and masked pixels are skipped, so the background shows
  through; the ranges are inclusive, which the corpus's own `min == max` key requires.
  `/DCTDecode` with a key and a stream `/Mask` (a stencil image) are refused by name.
- **`Tr` modes 4–7 clip to the glyph outlines** (`9.3.6`, Table 104): the polygons join the
  current clip under the non-zero winding rule and `q`/`Q` restores it. Mode 7 used to
  share mode 3's early return, so it neither painted nor clipped. A Type 3 glyph has no
  outline, so modes 4–7 report `text-clip` rather than clipping to an empty mask.

### Demo

- The wasm demo gains four samples for these features — the tiling cell
  (`colorkeymask.pdf`, whose key hides its own red band), the colour key, clipped text
  under `Tr` 4–7, and the Type 3 page that reports `text-clip` — each driven by a check in
  `demo-test.mjs` rather than left to look right. `pdf2-wasm` is **1.3.0** on both
  crates.io and npm; its bundle is 365 277 gzip against the 364 KiB budget.

### Compatibility

- **The MSRV is now 1.100** (raised from 1.87). The reason is the one the previous
  release could not act on: the three decoders `docs/adr/0004-image-decoders-and-the-msrv.md`
  deferred — `hayro-jpeg2000` 0.5.0, `hayro-jbig2` 0.4.0 and `hayro-ccitt` 0.5.0 —
  declare `rust-version = "1.92"`, and a tool that cannot read JPEG 2000 or JBIG2
  is a tool that cannot open a scanned contract. `1.100` is the current stable, so
  the MSRV job also becomes the guard against adopting an API that only exists in
  1.101; `.clippy.toml`'s `msrv` moves with it, because that pin *overrides* the
  manifest and would otherwise veto the 1.88-era APIs this release starts using.
  The library still builds with `--no-default-features --features alloc` for
  `thumbv7em-none-eabihf`, verified on 1.100.
- **What the new floor unblocks is recorded, with a number**
  ([ADR 0005](docs/adr/0005-msrv-1-100.md)): JPEG 2000 and JBIG2 need `rust-version =
  "1.92"` and the floor is now 1.100, so nothing technical blocks them — measured by
  linking them, `hayro-jpeg2000` costs **+76 052 gzip** and `hayro-jbig2` **+62 495**
  (both **+137 502**) against a 356 KiB npm bundle, so rank 9 is now a budget
  decision rather than a toolchain one. ICC colour management's dependency question
  also closed: `moxcms` 0.9.2 needs 1.89, is `BSD-3-Clause OR Apache-2.0` and pure
  Rust, so what remains there is the fidelity decision. The browser and WASI budgets
  are unaffected by either, because those modules contain no renderer.
- **The 1.88–1.100 sweep is recorded and adopted where it pays**
  ([`docs/MSRV.md`](docs/MSRV.md)): one line per release with a verdict. Used:
  `as_chunks` (ten sites), let-chains (thirteen), `array_windows` (the path stroker
  and the CFF ROS test), `assert_matches!` (twelve assertions in five test files).
  Refused with the reason: `strict_*` arithmetic (it panics where this crate must
  return an error), `if let` guards (every candidate is "do nothing when the operand
  is absent", so a guard needs a second arm that says nothing), the allocator API
  (a `#![forbid(unsafe_code)]` library cannot offer it).
- **`resolver = "3"`**, the Rust-version-aware resolver that edition 2024 makes
  the default: it prefers dependency versions whose own `rust-version` fits ours, so
  a cold `Cargo.lock` cannot pick a crate that needs a newer compiler than 1.100.
  Measured, not assumed: a lock rebuilt from nothing resolves **46 packages, the
  same versions as before, with nothing added or removed** (`aes 0.8.4`,
  `cbc 0.1.2`, `miniz_oxide 0.9.1`, `sha2 0.10.9` unchanged), and the benchmark
  stays inside its 10 % gate, so no baseline was re-recorded.
- **Edition 2024.** Every crate moves, and the migration found nothing to fix: both
  `cargo fix --edition` runs (root and each member) were no-ops, so the source was
  already 2024-compatible. What the edition *unlocks* is let-chains, and clippy's
  `collapsible_if` immediately asks for them at the thirteen nested `if let` sites
  that had no `else` and no escaping binding — one chain each, shape-only. The
  rustfmt 2024 style edition then reformatted the tree in a commit of its own
  (self-imports lead their group; a macro call in tail position loses its
  semicolon), so the next diff stays readable.

## [1.3.0] — 2026-11-17

**The renderer draws the page a writer meant, and says so when it cannot.** Twenty
rounds of measured work land together: every layer the earlier releases skipped —
`/Subtype /Form` XObjects, annotation appearance streams, `/ExtGState` with its
alpha, soft masks and sixteen blend modes, shadings through `/Function` objects,
the colour spaces that tint them, Type 1 / simple CFF / Type 3 fonts, JPEG (now
including CMYK) and CCITT fax images in all three modes — plus the bounds a reader
of untrusted files needs: a decoded-bytes budget, an object ceiling and a page
ceiling, each with a typed error naming the limit. Anti-aliasing was judged before
it was built and is gated at 1×1.

The corpus is unchanged at 23 files (22 fully readable, 23 rendered) because it was
the wrong instrument for this work; what moved is the *reports*, measured on the
302-page pdf.js sample as each round landed (2026-11-16): `Do` notes 119 → 100, `gs`
38 → 0, pages that render but say nothing 49 → 10, and a page that paints nothing is
now named (`drew-nothing`) instead of passing as blank.

Tool versions: `pdf2-render` and `pdf2-cli` follow the library at 1.3.0;
`pdf2-wasm` moves to **1.2.0** (crate and npm) because the wasm blob and its
dependency pin both carry this release. `docs/DEFERRED.md` records what is
deliberately still missing, with the reason and the unblock condition for each.

### Rendering

- **Type 1 fonts draw** (`/FontFile`, `/Subtype /Type1`): `crates/pdf2-render/src/type1.rs`
  reads the PostScript program in PFA or PFB form, decrypts its `eexec` section with
  the format's fixed key (and the charstrings with `4330` unless `/lenIV` is `-1`),
  reads `/Subrs` and `/CharStrings`, and interprets the drawing operators —
  `hsbw`, `sbw`, the moveto/lineto family, `rrcurveto`, `closepath`, `callsubr`,
  `callgsubr`, `return`, `endchar`, `div` and the flex group — with hints popped and
  ignored. `seac` and `callothersubr` are refused by name rather than approximated.
  No corpus page carries a Type 1 program, so the proof is the generated
  `tests/fixtures/type1.pdf`: three glyphs, one drawn through `callsubr`, checked as
  three ink bands in `crates/pdf2-render/tests/type1.rs`, and a second test that a
  program without an `eexec` section is reported (`font:FontFile`) rather than drawn
  as nothing.

- **Two-dimensional CCITT fax images draw** (`/CCITTFaxDecode`, `/K` > 0 and
  `/K` −1): T.4 §4.2.1.2's changing-element model — the coding line is a list of
  change positions whose parity is the run's colour, `b1`/`b2` are tracked on the
  reference line as `a0` advances, and the modes are pass, horizontal and vertical
  ±3 with a backward vertical walking the list back. G4 codes every line this way;
  G3 mixed mode reads the tag bit after an EOL, and the EOL is *looked for* even
  when `/EndOfLine` is absent because writers emit it anyway. The corpus page draws
  all six of its images — `/K` −1, 0 and 1, both `/EndOfBlock` values — and reports
  every operator supported, where it reported four `Do` notes. The structure
  follows pdf.js's `ccitt.js` (Apache-2.0, pinned), recorded in
  `THIRD-PARTY-NOTICES.md`; an earlier attempt at this was withdrawn as
  plausible-but-wrong, and the difference between the two is the tracked reference
  position.

- **CMYK JPEG images draw** (`7.4.8`): a four-component `/DCTDecode` image is
  decoded as CMYK (its RGB path assumes uninverted samples and comes out black),
  the Adobe APP14 inversion is undone — unless the writer stated it as `/Decode`,
  which is the same statement and must not be applied twice — and the samples
  become RGB by the multiplicative rule. `cmykjpeg.pdf`'s photograph draws instead
  of being reported, and `tests/fixtures/cmyk-jpeg.pdf` pins four ink quadrants
  (white, cyan, red, black) to ±8 of the arithmetic. Against an independent
  decoder (Pillow) the page matches to **8 mean absolute units** on all three
  channels.

### Documentation

- **`docs/DEFERRED.md`**: one page for everything deliberately not done yet — the
  seven items out of scope for the 2026-11-16 plan (editing, forms filling and
  annotation authoring, conformance validation, JPX/JBIG2 until the MSRV moves,
  ICC colour management, tiling patterns, colour-key `/Mask`, the `Tr` clipping
  half), the ADR's non-goals, and the two constructs refused by name (CMYK DCT,
  CCITT two-dimensional coding) with the brief for whoever picks each up. Each row
  names its ledger row or ADR line, so the register and `docs/FEATURES.md` cannot
  drift apart.
- `docs/ROADMAP-NEXT.md`'s ranking now marks what shipped: ranks 8, 10d, 10e, 10g
  and 12b ✓, ranks 9, 10, 10c and 12 as half, and 10b, 11, 12's second half and 13
  as deferred with the reason.

- **Object and page ceilings** (`Error::TooMany`): `Document::set_object_limit`
  (default 1 048 576) bounds how many objects may be *held*, and
  `Document::set_page_limit` (default 131 072) bounds a page-tree walk, so a
  crafted cross-reference or `/Pages` is refused with a typed error naming the
  limit instead of costing unbounded parse time and memory. Both are settable and
  both can be lifted; `tests/bounds.rs` proves they fire and that raising them lets
  the same document through. A generated 65 000-object document measures the cost
  this bounds (~10.7 ms and 9 MB per open and page walk).
- **Type 3 fonts draw** (`9.6.5`): a Type 3 glyph is a content stream, and each
  now runs in glyph space — `/FontMatrix` first, then the text rendering matrix —
  with the font's own `/Resources`; codes reach glyph names through `/Encoding`'s
  `/Differences`, `d0`/`d1` are read, and the advance comes from `/Widths`. A
  glyph that shows text in its own font stops at the form depth cap instead of
  recursing. `Type3WordSpacing.pdf` and `ContentStreamCycleType3insideType3.pdf`
  draw and report every operator supported.
- **Simple-font CFF programs draw** (`9.9`, `/FontFile3` with `/Subtype /Type1C`):
  a bare CFF has no `cmap`, so its charset's glyph **names** are the route — the
  Top DICT's ROS says whether the charset holds CIDs or names, and a name comes
  back to a character. `ShowText-ShadingPattern.pdf` sets its text in the
  embedded Arial subset and no longer reports `font:FontFile3`. Type 1
  (`/FontFile`, `eexec`) is still reported.
- **`cs`/`scn` select colour spaces, and a shading pattern paints** (`8.6.8`,
  `8.7.4`): the content stream's colour operators now choose a tint space
  (`/Separation`, `/DeviceN`) or a `/Pattern` space, and an `scn` naming a
  `/PatternType 2` fills the path with that shading — `ShowText-ShadingPattern.pdf`
  draws its gradient swatch and reports only its simple-CFF font. Tiling patterns
  (`/PatternType 1`) are still reported.
- **`/Separation` and `/DeviceN` colour spaces are read** (`8.6.6.4`,
  `8.6.6.5`): where a shading or an image names one, its tint runs through the
  space's own `/Function` into the alternate space —
  `function_based_shading_cmyk.pdf`'s `/Spot` gradient now draws, and
  `tests/fixtures/separation.pdf` pins the arithmetic (half a tint is half ink).
  `/Pattern` colour spaces in the content stream are still reported.
- **Shadings draw** (`8.7.4`, types 1–3): axial, radial and function-based
  shadings are sampled per pixel through their `/Function`, inside the current
  clip and with the fill alpha and blend mode, so a gradient under `/ca` looks
  like the rest of the page. `axial_shading_many_inputs.pdf` and
  `function_based_shading*.pdf` — five corpus pages of gradients — now draw with
  no `sh` note. Mesh shadings (types 4–7) are reported by name.
- **`/Function` objects are read** (`7.10`): the renderer parses and evaluates
  types 0 (sampled, with bit unpacking and multilinear interpolation), 2
  (exponential), 3 (stitching, choosing by `/Bounds` and mapping through
  `/Encode`) and 4 (the PostScript calculator — Table 42's operators including
  `if`/`ifelse`, bounded to 4096 steps and 128 stack entries because a function is
  data from an untrusted file). Type 1 is refused by name. Every `/Function` in
  the five corpus shading pages parses and evaluates; nothing paints with them
  yet, since `sh` is the next step.
- **One-dimensional CCITT fax images decode** (`7.4.6`): `src/fax.rs` reads the
  bit stream, honours the whole `/DecodeParms` set (`/K`, `/Columns`, `/Rows`,
  `/EndOfLine`, `/EncodedByteAlign`, `/EndOfBlock`, `/BlackIs1`) and decodes the
  T.4 run-length lines into one-bit rows, which the image path widens to samples.
  The public `Filter` enum is deliberately unchanged — a fax stream is a bitmap
  decoder rather than a byte filter, so `Document::decode_stream` dispatches it
  after decryption, and `cargo semver-checks` stays quiet.
  `ccitt_EndOfBlock_false.pdf` draws its two `/K 0` images — legible text, which is
  the proof the tables are right — and reports the four two-dimensional ones
  rather than half-decoding them.
- **`/DCTDecode` (JPEG) images draw** (`7.4.8`): `zune-jpeg` decodes them behind
  the `dct` feature (on by default, `MIT OR Apache-2.0 OR Zlib`, MSRV 1.75), the
  size is taken from the JPEG's own header and checked against the decode budget
  before the pixels are built. `cmykjpeg.pdf` and `alphatrans.pdf` — the two
  corpus pages that used to render blank — now draw their artwork, and
  `cmykjpeg.pdf` joins the oracle cases. The dependency costs **66.8 KB gzip** on
  the npm bundle (245 656 → 312 415), so that budget moved 260 → 320 KiB with the
  measurement recorded, and the feature is optional for a size-sensitive build.
- **Anti-aliased rasterisation** (`10.7`): polygons and glyphs are filled from
  four sub-scanlines per device row with exact horizontal coverage, summed and
  blended once per pixel — so the staircase along every glyph and curve is gone.
  Measured, not asserted: at full resolution `book#1`'s mean distance to the
  oracle median falls from 3.68 to 2.58 channels, and the new
  `corpus/aa-ceilings.tsv` gate sits between the two numbers, so a renderer
  without it fails CI. Every committed golden was re-blessed.
- **The sixteen `/BM` blend modes are applied** (`11.3.5`): every mode in Table
  136 — the twelve separable ones per channel and the four non-separable ones
  over the colour triplet — uses the CSS formulae the standard refers to, composed
  as `(1-a)·Cb + a·B(Cb, Cs)` over an opaque backdrop. `blendmode.pdf`, which
  sets all sixteen, now reports nothing unsupported.
- **Luminosity soft masks are applied** (`11.6.5.2`): an `/ExtGState` `/SMask`
  with `/S /Luminosity` renders its `/G` form onto black and multiplies the
  result into the page's coverage mask, so a masked logo fades by its mask
  instead of drawing as a rectangle. `/SMask /None` — which `cmykjpeg.pdf`
  carries, and which an earlier round mistook for a mask — is no mask at all,
  and an `/S /Alpha` mask keeps the `gs` note instead of being approximated,
  because this rasteriser has no transparent canvas.
- **Constant alpha and the line state come from `/ExtGState`** (`8.4.5`):
  `/ca` and `/CA` now reach fills, strokes, text and images (the canvas already
  blended with an alpha, so this was wiring plus the state plumbing), `/BM
  /Normal` is accepted, and `/LW`, `/LC`, `/LJ`, `/ML` and `/D` are read from the
  dictionary. All of it travels with `q`/`Q`. A state that carries a `/SMask` or
  a non-normal `/BM` keeps its `gs` note — half-applying a soft mask would look
  correct and not be.
- **Annotation appearance streams draw** (`12.5.5`): a page whose `/Contents` is
  empty and whose visible content is `/Annots → /AP → /N` now renders — the
  appearance is placed by mapping its transformed `/BBox` onto the annotation's
  `/Rect`, `/AS` picks from a state dictionary, and invisible, hidden or no-view
  annotations (`/F`) are skipped. It is the shape behind 25 of the 49 sample
  pages that were blank *and reported nothing*, which was this renderer's worst
  failure mode: an empty page with no explanation.
- **Form XObjects draw** (`8.10`): `Do` on a `/Subtype /Form` stream now runs it
  as a nested content stream — the form's `/Matrix` concatenated into the CTM,
  its `/BBox` clipping what it paints, its `/Resources` replacing the current
  dictionary (and inherited when the form declares none), and nesting capped at
  `MAX_FORM_DEPTH` so a form that draws itself is reported once instead of
  followed. This is the measured coverage gap: **39.4 %** of the pages in a
  302-page sample report `Do` without it (`docs/RENDERING-QUALITY.md`).

- **An image is measured before it is decoded** (`8.9.5`): `/Width × /Height ×
  components` is compared with the document's budget *before* the stream is
  touched, so a page claiming 10 000 × 10 000 pixels over ten bytes of payload
  fails with `Error::Limit` rather than allocating what it claims. Verified by
  decoding order in `crates/pdf2-render/tests/bounds.rs`: the same stream is
  invalid Flate, and the error is about the budget, not the payload.
- **Decoded streams are bounded** (`7.4`, `7.6.1`): every stream decodes under a
  256 MiB budget (`filter::DEFAULT_DECODE_LIMIT`), settable per document with
  `Document::set_decoded_limit`, and a stream that would pass it fails with the
  new `Error::Limit` instead of allocating. Flate is capped *while* inflating, so
  the refusal costs no more memory than the budget itself. Measured before the
  change: a 1 043 364-byte file expanded to 1 073 741 824 bytes in 0.43 s — a
  decompression bomb that a browser tab or a server parsing uploads cannot
  survive. The default matches mupdf's `FZ_STORE_DEFAULT` (256 MiB); the budget
  is a new behaviour, which is why this is a patch release and not a silent fix.

Renderer work from [`docs/RENDERING-QUALITY.md`](docs/RENDERING-QUALITY.md), the
first three items of a measured plan:

- **Filling only touches the rows an outline reaches** (`10.7`). `fill_polygons`
  scanned the whole canvas for every fill, so a page of 2 000 glyphs walked
  2 000 × height rows. Bounding the scanlines to the polygon's extent takes the
  `book.pdf` page from **74.8 ms to 4.3 ms** (17×) in a release build.
- **A font program with no `cmap` is named, not guessed** (`9.6.4`). A simple
  TrueType font with no character map cannot be decoded from its codes; the page
  now reports `font:TrueType-without-cmap` instead of drawing an empty page under
  "all operators supported". Using the code as the glyph id was tried and
  rejected: pdf.js's `TrueType_without_cmap.pdf` has 141 glyph ids, no map and
  mostly empty charstrings, so the guess drew nothing there and would draw wrong
  glyphs where it drew anything.
- **A page that paints and stays empty says `drew-nothing`** (`10.7`). Every
  painting operator is counted, and a page that ran them and produced a raster of
  nothing but its background is reported instead of claiming full support. Silent
  blanks were the worst failure this renderer had: 49 of 160 blank pages in a
  300-file pdf.js sample, 25 of them annotation form streams.
- **Glyphs are parsed once, not per occurrence**: a per-font cache of
  character → glyph id and glyph id → outline (`book.pdf` at scale 0.25:
  5.4 → 2.5 ms), shared by a font's clones.

## [1.2.0] — 2026-11-15

**Text and rendering agree.** Nine roadmap items land together, and the proof is
one number: the committed corpus of 23 real files goes from **21 parsed and 14
fully readable** to **23 parsed and 22 fully readable**. Composite fonts extract
their text, CFF fonts draw, encrypted files from the last twenty years open, CJK
pages read, and the mistakes that made those fail were as often ours as the
files' — a `startxref` counting the wrong byte, a `bfrange` increment, a charset
used as a glyph id.

- **`/CropBox` is the visible page box** (`14.11.2`): the renderer rasterises the
  crop box rather than the media box, so a page with a crop box draws the region
  a viewer shows. The golden fixture `cropbox.pdf` pins it.
- **CJK text extracts through a predefined CMap** (item 5): the Adobe-Japan1
  `90ms-RKSJ-H` code → text table ships as generated data (`cargo xtask cmaps`,
  7 876 mappings, 19 967 B), so a page that encodes Shift-JIS without a
  `/ToUnicode` map extracts its text — `90ms_rksj_h_sample.pdf` now reads
  `日本語テスト`, moving the corpus to **22 of 23 fully readable**. Adobe's CMap
  resources are BSD-3-Clause: the notice travels in `THIRD-PARTY-NOTICES.md`,
  `deny.toml` allows the licence, and the wasm budget moved 150 → 160 KiB with
  the +13.5 KB gzip measured and explained in `docs/PERFORMANCE.md`. Other CMaps
  are refused by name until their data is added.
- **CFF fonts draw their outlines** (`9.6.5`, item 4): a `/CIDFontType0C`
  program — bare CFF with no OpenType container — is wrapped in the smallest
  sfnt `ttf-parser` will read, and its charset is inverted so a CID finds its
  glyph instead of being used as a glyph id. The two corpus pages that reported
  `font:CIDFontType0` (`cid_cff.pdf`, `Embedded_font.pdf`) now render. **No new
  dependency**: `skrifa` needs the same container and was measured to reject a
  bare CFF (`Invalid sfnt version 0x01000404`) — see
  `docs/adr/0003-cff-without-a-dependency.md`.
- **`Tr` (text rendering mode) is honoured** (`9.3`): modes 1, 2, 5 and 6 stroke
  the glyphs, 3 and 7 draw nothing, and the mode is saved with the graphics
  state. Invisible text layers no longer leak into renders, and `Tr 0` is no
  longer reported as an unsupported operator.
- **Encrypted files from revisions 2–4 are read** (`7.6.2`–`7.6.4`): `/V 1`,
  `/V 2` and `/V 4` — RC4 with 40- to 128-bit keys, and AES-128-CBC — with the
  file key MD5 derives from the padded password, `/O`, `/P` and the trailer's
  `/ID`, the per-object key each string and stream needs, and the owner-password
  path of Algorithm 7. `/R 5` stays refused. Two generated revision-4 fixtures
  (RC4 and AES-128) decrypt to the same object graph as their plaintext twin.
- **A `startxref` that points inside the table is repaired** (`7.5.5`): the
  nearest `xref` keyword before the hint is tried before the file is refused, so
  a writer that counted the wrong offset no longer costs the whole document.
  `tests/fixtures/startxref-hint.pdf` pins the pattern, and the corpus's last
  unparseable file now reads: **23 of 23 parse, 21 of 23 fully readable**.
- **`/StmF` and `/StrF` `/Identity` mean no ciphertext** (`7.6.5`): a file that
  declares both is legal, holds nothing encrypted, and no longer has to be
  refused for failing a password check it does not have.
- **Composite (Type0) fonts extract text** (`9.7`, `9.10.3`): a font with an
  Identity encoding and a `/ToUnicode` map now decodes — codes split by the
  CMap's code space, text from `bfchar`/`bfrange`, and CID advances from `/W` and
  `/DW` so a gap between runs becomes a space. Five corpus files that reported
  `unsupported: composite (Type0) fonts` now extract their text, moving the
  corpus from 15 to 20 fully readable of 23. CMap-encoded CJK fonts
  (`/90ms-RKSJ-H`) and composite fonts without a `/ToUnicode` map are still
  reported, by name.
- **Extracted text is in reading order** (`9.4`): the interpreter accumulates
  positioned lines and sorts them (descending `y`, then `x`) before joining, so a
  page painted out of order reads top to bottom. The corpus page
  `ShowText-ShadingPattern.pdf`, painted 2, 1, 4, 3, now extracts 1, 2, 3, 4. The
  public API is unchanged — text only, no spans — and
  `docs/adr/0002-text-extraction-shape.md` records that decision, its limits and
  what would revisit it.
- **A free entry's generation above 16 bits is clamped** (`7.5.8`): the brain of
  the xref table's free-list head is never used for a lookup, and some writers
  say 65536 where the standard says 65535; the file now reads instead of failing
  with `malformed cross-reference generation`. The corpus's
  `ContentStreamCycleType3insideType3.pdf` and the new fixture
  `xref-generation.pdf` carry the pattern.
- **`/UserUnit` is honoured** (`7.7.3.4`): `Document::page_user_unit` reads the
  inheritable attribute (defaulting to 1) and the renderer multiplies its scale
  by it, so a page that declares a unit scale rasters at the size the file
  intends.
- **Extraction, rendering and the corpus are checked by jobs that can fail**:
  the oracle job now also times each case against `corpus/render-budget.tsv`
  (`docs/PERFORMANCE.md` §Render time), and a weekly Tier B job publishes a
  failure histogram over pdf.js's and veraPDF's trees — 92.0% readable on a
  200-file sample (`docs/CORPUS.md` §Tier B).

Released together, each requiring `pdf2` 1.2.0 or newer: **`pdf2-render` 1.2.0**,
**`pdf2-cli` 1.2.0**, **`pdf2-wasm` 1.1.0** and npm `pdf2-wasm` 1.1.0. `pdf2` is
the only crate whose public API changed shape is the renderer's behaviour; the
library's own API grew two methods (`Document::page_user_unit`,
`Encryption::new_with_id`) and changed none.

## [1.1.1] — 2026-11-14

Tool releases that pick up the PDF 1.x reader: `pdf2-render` 1.1.1,
`pdf2-cli` 1.1.0, `pdf2-wasm` 1.0.5 and npm `pdf2-wasm` 1.0.8 all require
`pdf2` 1.1.0 or newer, so a fresh resolve gets a renderer, a CLI and a wasm
build that open PDF 1.x files instead of refusing them at the header.

## [1.1.0] — 2026-11-14

**Reads PDF 1.x.** The header check accepted only `%PDF-2.x`, so the library
refused every real-world file at byte 0 — the corpus run in `docs/CORPUS.md`
rejected 23 of 23. The gate now accepts `1.x` and `2.x` (other versions are still
refused), which is the whole change: no parser behaviour is version-gated
elsewhere.

Measured on the same corpus (`cargo xtask corpus`): **21 of 23 files parse and
render, 14 are fully readable**; the nine remaining failures are pre-existing
gaps, now measurable — composite (Type 0) extraction on 7 files, one
cross-reference generation edge case, and one encrypted file (the 1.x-era
RC4/AES-128 revisions are not implemented).

### `pdf2-render` 1.1.0

Composite (Type 0) fonts render: two-byte codes from an Identity CMap, CIDs
mapped to glyph ids through `/CIDToGIDMap` (identity or a stream), advances from
`/W` with `/DW` as the default, and glyph outlines from the embedded TrueType
program. This is the font family most CJK and many modern Latin documents use,
and it used to be reported as unsupported.

`tests/fixtures/book.pdf` sets six paragraphs of public-domain prose in an
embedded Crimson Text subset (OFL, committed with its licence), typeset by the
fixture generator from the font's own advances: the embedded-TrueType path
exercised the way a reader would judge it.

The fixture carries the proof rather than a promise: the generator writes a real
TrueType program whose `A` is a box and whose `B` is the same box with a hole, one
page embeds it as a simple font, and two more draw `A B A` from two-byte codes —
the last one through a `/CIDToGIDMap` stream that swaps the glyphs, so the same
codes draw `B A B`.

Still unsupported, and now reported by reason: `/CIDFontType0` (CFF programs),
CMap streams other than Identity, and composite fonts with no embedded program.
Text *extraction* from composite fonts needs `ToUnicode` CMaps and is the next
step.

## [1.0.4] — 2026-11-14

- `renderPageToCanvas` returns the renderer's report as JSON (`{"reason": count}`,
  empty when everything was drawn), so a page that is blank because its font is
  unsupported can say so instead of looking broken.
- The npm package keeps the name `pdf2-wasm`: npm refuses `pdf2` with
  `403 Package name too similar to existing packages pbkdf2,pbf,pm2,pify`, and
  only a scoped name could change that. `publishConfig.provenance` also goes,
  because it only resolves under CI's OIDC and fails a local publish with
  `provider: null`; the tag path still publishes with provenance.
- The demo imports the wasm module with a build stamp from `build.json`:
  GitHub Pages serves fixed filenames with a cache lifetime, and a cached wasm
  from an older build drew blank pages where the current one draws text.

## [1.0.2] — 2026-11-14

Text gets the document's own metrics, and fonts that cannot be drawn are said out
loud instead of being approximated:

- **`/Widths` and `/MissingWidth`** are used for advances, so a base-14 font
  spaces its text the way the file asks instead of a uniform 0.6 em.
- **Unsupported font families are reported**: `/Type0` (CID) and `/Type3` are not
  painted at all, and embedded Type 1 (`/FontFile`) and CFF (`/FontFile3`)
  programs are painted with the fallback *and* counted, so a page that could not
  be drawn says so through `Report`.
- `tests/fixtures/calibration.pdf` gained a `/Widths` page and an unsupported
  font page, both pinned by probes and goldens; `docs/RENDERING.md` has the
  support matrix.
- The npm package is published as **`pdf2`** (1.0.6) rather than `pdf2-wasm`:
  `import init, { open } from 'pdf2'`. The old name is deprecated and points
  here; the crate keeps its name.
- npm `pdf2-wasm` 1.0.4 is published as a package root — wasm, glue, TypeScript
  declarations, manifest, README and licences — instead of a `demo/` subtree,
  and ships both licence texts.

## [1.0.1] — 2026-11-14

Renderer bug fixes, found by the new calibration fixture rather than by the
golden images, which had nothing curved in them:

- **Curves.** `c`, `v` and `y` took their end point from the wrong operands, so
  every Bézier was drawn to its last control point; curves are now the curve.
- **`/Decode`** is applied to image samples, including `/Indexed` index ranges.
- **Joins.** Miter, round and bevel are drawn as asked, and the miter limit
  `M` is honoured with the standard cut-back to a bevel.
- **`/Rotate`** turns the page and swaps the canvas dimensions for 90/180/270.

`docs/RENDERING.md` maps every covered clause to the page and assertion that
proves it, and lists what is still unimplemented.

## [1.0.0] — 2026-11-14

The 1.0 release. The public API is frozen: `1.x` changes no signatures and no
documented behaviour.

### Contents

- `pdf2` 1.0.0 — PDF 2.0 reader and writer: classic and stream cross-references,
  object streams, Flate/LZW/ASCII/RunLength filters with predictors, the
  document model with inherited page attributes and XMP metadata, text
  extraction for simple fonts, the writer (`Document::new()` … `save()`), and
  AES-256 `/V 5 /R 6` decryption.
- `pdf2-render` 1.0.0 — paths, fills, strokes, dashes, clips, transforms, text
  and image XObjects, pinned by golden images.
- `pdf2-cli` 1.0.0 — `info`, `pages`, `text`, `check` with `--json`.
- `pdf2-wasm` 1.0.0 — the same library and renderer in the browser, with a
  GitHub Pages demo; also on npm as `pdf2-wasm` (`npm install pdf2-wasm`).

### Compatibility

The API, the fixture corpus and the renderer goldens are unchanged since
`0.7.0-rc.1`. Semver from here covers the public API and the file-format
behaviour documented in `docs/SPEC-MAP.md`; see the README's compatibility
policy for what it does not cover.

## [0.7.0-rc.1] — 2026-11-14

First release candidate. **The public API is frozen from this release**: after
it, only bug fixes and internal changes until 1.0.0.

### Changed

- Version scheme: the library jumps to `0.7.0-rc.1` so that `1.0.0` is the next
  minor; the tools in this repository move to `0.1.0-rc.1` in step
  (`pdf2-render`, `pdf2-cli`, `pdf2-wasm`).

### Compatibility

Everything from `0.2.0-alpha.2` is unchanged: no public item was removed or
renamed, and the fixture corpus plus the renderer goldens are byte-identical.
See `docs/MIGRATING.md` for the alpha.1 → alpha.2 feature notes.

## [0.2.0-alpha.2] — 2026-11-14

The library gained its `no_std` build and a public encoding API; the rendering,
CLI and WebAssembly crates were released on top of it.

### Added

- `pdf2::Encoding`: simple-font code → character mapping (`StandardEncoding`,
  `WinAnsiEncoding`, `/Encoding` names and dictionaries, `/Differences`, glyph
  names), shared by text extraction and rendering.
- Feature flags: `std` (default) and `alloc`; the crate builds as `no_std` with
  `core` + `alloc` on bare-metal and wasm targets. `Document::open(&[u8])` is
  the entry point without a file system.

### Changed

- `flate2` was replaced by `miniz_oxide`, dropping a dependency and the last
  `std::io` use in the library.
- Dictionary and xref lookups use `alloc`-only collections (`BTreeMap`,
  `BTreeSet`), removing the last `std`-only container from the core.

### Fixed

- `classic-xref.pdf` declared no `/Resources` for the page it repaints; the
  content stream's `/F1` is now declared.

## [0.2.0-alpha.1] — 2026-11-14

First release of the PDF 2.0 implementation. The crate is still alpha: the
read side is broad and fixture-tested, the write side is deliberately small,
and the public API may change before 0.2.0.

### Reading

- Object model for every base type, parsed and re-serialized byte-for-byte,
  with correct escaping for names, literal strings and hex strings.
- Tokenizer and parser for direct and indirect objects, including `stream` …
  `endstream` payloads delimited by `/Length`.
- Classic cross-reference tables with subsections, free entries and `/Prev`
  chains; cross-reference streams (`/Type /XRef` with `/W` and `/Index`);
  object streams (`/ObjStm`); hybrid files (`/XRefStm`).
- Lazy object fetching with a cache.
- Filters: FlateDecode (zlib and raw DEFLATE), LZWDecode with `/EarlyChange`,
  ASCIIHexDecode, ASCII85Decode, RunLengthDecode, plus `/Filter` and
  `/DecodeParms` arrays, PNG 10–15 and TIFF 2 predictors, and indirect
  `/Length`.
- Document model: catalog, page tree with inherited `/MediaBox`, `/CropBox`,
  `/Rotate` and `/Resources`, page content streams, and XMP `/Metadata`.
  `/Count` is treated as a hint and never trusted.
- Content-stream interpretation and text extraction for simple fonts
  (`StandardEncoding`, `WinAnsiEncoding`, `/Differences`), with `BT`/`ET`,
  `Tf`, `Td`, `TD`, `T*`, `TL`, `Tm`, `Tj`, `TJ`, `'` and `"`; inline images
  are skipped.
- AES-256 decryption: standard security handler `/V 5 /R 6`, user and owner
  passwords, Algorithm 2.B password hashing, per-object-string and stream
  decryption honouring `/EncryptMetadata`, and the `/Perms` tamper check.
  Deprecated revisions (RC4, AES-128, `/R 5`) are refused with an error.
- No `unsafe` (`#![forbid(unsafe_code)]`) and no panics on malformed input:
  `tests/robustness.rs` opens every fixture from every truncation all the way
  through sampled mutations and deletions.

### Writing

- `Document::new()` … `save()` emits a `%PDF-2.0` file with a Flate-compressed
  `/ObjStm`, a `/Type /XRef` cross-reference stream with recorded byte offsets,
  XMP `/Metadata`, and no `trailer` or `Info` dictionary.
- `add_page` appends pages with a content stream and a shared Helvetica `/F1`
  resource; `save_to_path` writes to disk.

### Tooling

- Nine committed fixtures, six generated by `tests/fixtures/make_fixtures.py`
  and the encryption pair by `examples/make_encrypted_fixture.rs`; both are
  deterministic.
- `docs/SPEC-MAP.md` maps ISO 32000-2 clauses to modules.
- CI on stable, beta and MSRV 1.87; publishing to crates.io through trusted
  publishing on a `v*` tag.

[0.2.0-alpha.1]: https://crates.io/crates/pdf2/0.2.0-alpha.1
[0.2.0-alpha.2]: https://crates.io/crates/pdf2/0.2.0-alpha.2
[0.7.0-rc.1]: https://crates.io/crates/pdf2/0.7.0-rc.1
[1.0.0]: https://crates.io/crates/pdf2/1.0.0
