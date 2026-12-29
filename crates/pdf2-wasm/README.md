# pdf2-wasm

PDF 2.0 in the browser: open, inspect, render, edit and create PDF files with
the [`pdf2`] crate compiled to WebAssembly. No dependencies, no server, and the
bytes never leave the page.

```sh
npm install pdf2-wasm
```

```js
import init, { open } from 'pdf2-wasm';

await init(); // fetches and instantiates pdf2_wasm_bg.wasm
const response = await fetch('file.pdf');
const doc = open(new Uint8Array(await response.arrayBuffer()));

doc.version();      // "2.0"
doc.pageCount();    // 1
doc.pageSize(0);    // [612, 792]
doc.text(0);        // extracted text
doc.renderPageToCanvas(0, 1.5, canvasElement);
```

TypeScript declarations ship with the package. The wasm module is fetched
relative to the glue by default; pass `{ module_or_path }` to `init()` to load
it yourself, for example from a bundler asset or a `Uint8Array`.

## API

| Export | What it does |
| --- | --- |
| `init(options?)` | instantiate the module; call once before using anything else |
| `open(bytes, password?)` | parse a document; throws on a malformed file or a wrong password |
| `doc.version()` | header version, e.g. `"2.0"` |
| `doc.isEncrypted()` | whether the file was encrypted (revisions 2–6 are read: RC4, AES-128 and AES-256) |
| `doc.encryptionInfo()` | non-secret security-handler details (`version`, `revision`, `keyLength`, `encryptMetadata`, `stringCipher`, `streamCipher`, `embeddedCipher`, `cryptFilters`), or `null` when unencrypted |
| `doc.pageCount()` | number of pages |
| `doc.pageSize(index)` | `[width, height]` in points, after `/Rotate` |
| `doc.pageImages(index)` | image XObjects and inline images on a page as structured objects (see [Page inventory](#page-inventory)) |
| `doc.pageImageData(index, imageIndex)` | one page image's bytes as a `Uint8Array`, in `pageImages` order; terminal codecs stay encoded |
| `doc.pageFonts(index)` | font resources on a page as structured objects (see [Page inventory](#page-inventory)) |
| `doc.pageInventory(index)` | one page's `{images, fonts}` inventory |
| `doc.pageFontProgram(index, name)` | decoded embedded font program bytes as a `Uint8Array`, or `null` when absent |
| `doc.pageThumbnail(index)` | a page `/Thumb` thumbnail's `{width, height, bitsPerComponent, colorSpace, filters, bytes}` metadata, or `null` |
| `doc.pageThumbnailData(index)` | a page `/Thumb` payload as a `Uint8Array`, or `null`; non-image filters are decoded and the terminal codec kept |
| `doc.text(index)` | text on a page, in reading order; composite fonts decode through `/ToUnicode` or the predefined CMap the crate ships, and a font with no mapping throws an error naming what is missing |
| `doc.metadata()` | the XMP packet as text, when the document has one |
| `doc.renderPage(index, scale)` | RGBA8 `Uint8ClampedArray`; `scale` is device pixels per point |
| `doc.renderPageToCanvas(index, scale, canvas)` | the same, drawn straight onto a canvas |
| `doc.layers()` | optional-content groups (layers) in `/OCGs` order as `{id, objectNumber, name, intent, visibleByDefault, usage}` objects; empty when the document has none |
| `doc.layerConfiguration()` | the `/D` configuration metadata as `{baseState, on, off}`, or `null` when absent |
| `doc.renderPageWithLayers(index, scale, overrides?)` | `renderPage` under per-call layer overrides |
| `doc.renderPageToCanvasWithLayers(index, scale, canvas, overrides?)` | `renderPageToCanvas` under per-call layer overrides |

## Page inventory

`pageImages(index)` lists the page's `/Resources /XObject` image entries followed
by inline images from its content streams. Each object carries `name`, `object`
(`"<number> <generation>"` or `null`), `inline`, `width`, `height`,
`bitsPerComponent`, `colorSpace`, `filters`, `mask`, `predictor` and
`interpolate`. `pageFonts(index)` lists the page's `/Resources /Font` entries
with `name`, `object`, `subtype`, `baseFont`, `encoding`, `embedded`,
`toUnicode`, `widths`, `defaultWidth`, `firstChar`, `lastChar` and
`descendants` (each with `object`, `subtype`, `baseFont`, `embedded`, `widths`
and `defaultWidth`). `pageInventory(index)` returns both arrays as
`{images, fonts}`. `pageFontProgram(index, name)` decodes the named resource's
embedded `/FontFile`, `/FontFile2` or `/FontFile3` program (following a
composite font's `/DescendantFonts` to its first embedded program) and returns
the bytes as a `Uint8Array`, or `null` when the name is absent or the font has
no program; decoding is bounded by the document's decoded limit and failures
throw a structured JavaScript error. `pageImageData(index, imageIndex)` returns
the selected image's bytes as a `Uint8Array`: generic filters and predictors
are decoded, while a terminal `/DCTDecode`, `/JPXDecode`, `/JBIG2Decode` or
`/CCITTFaxDecode` payload is unwrapped from any earlier generic filters and
returned still encoded (the matching `pageImages` entry names the filter);
inline images are decoded from the page content stream. An out-of-range page or
image index and an over-cap decode throw a structured JavaScript error. A page
without the corresponding resources returns empty arrays; malformed or
over-cap resource dictionaries throw a structured JavaScript error. The same
readers back the crate's `Document::page_images`, `Document::page_image_data`,
`page_fonts`, `page_font_program` and `page_inventory` methods and the CLI's
`images` and `fonts`
commands. `pageThumbnail(index)` and `pageThumbnailData(index)` expose a page's
`/Thumb` image metadata and payload; `doc.setPageThumbnail(index, width, height,
rgb)` / `doc.clearPageThumbnail(index)` and the matching `PdfBuilder` methods
author or remove a Flate `/DeviceRGB` 8-bit thumbnail from a `Uint8Array` of raw
RGB8 samples and return the updated bytes.

## Links and actions

`links(index)` lists a page's link annotations as `{rect, contents, action, target}`
objects, and `openAction()` returns the catalog's `/OpenAction` (or `null`) in the
same shape. Beyond `"uri"` and `"goto"` (1-based `page` plus `kind`), the
structured action types add fields beside `action` and `target`:

- `"gotor"`: `file`, 1-based `page` or `name`, `kind`, `newWindow`
- `"gotoe"`: `file`, 1-based `page` or `name`, `kind`, `newWindow`, and
  `targetChain` (a nested `{relationship, name, page, pageName, annotation,
  annotationName, target}` object chain, or `null`)
- `"gotodp"`: `part` (the `"<number> <generation>"` `/DPart` object id) and the
  same id in `target`
- `"launch"`: `file`
- `"thread"`: `file` and `thread` (either may be `null`)
- `"hide"`: `fields` (an array of field names; empty means all) and `hidden`
- `"named"`: `name` (e.g. `"NextPage"`)
- `"other"`: `target` names why an unknown or malformed action was not modelled

`openAction()`, `outlines()` and `catalogAdditionalActions()`/
`pageAdditionalActions()`/`fieldAdditionalActions()` expose the same complete
action objects, and `setFieldAction`, `addLinkWithAction`, `setLinkAction`,
`setOutlines`, `setCatalogAdditionalActions`, `setPageAdditionalActions` and
`setFieldAdditionalActions` accept them. A `gotoe` target chain is bounded to
64 levels and a JavaScript cycle is refused; a `gotodp` part must be a declared,
`/Type /DPart` object of the document.

```js
const imageBytes = doc.pageImageData(0, 0);
const [link] = doc.links(0);
if (link.action === 'hide') {
  console.log(link.fields, link.hidden);
}
if (link.action === 'gotoe') {
  console.log(link.file, link.targetChain?.relationship);
}
doc.openAction(); // { action: 'named', target: 'NextPage', name: 'NextPage' }
```

## Creating documents

`PdfBuilder` creates a new PDF 2.0 file from scratch; `save()` returns the
complete document as a `Uint8Array` that `open()` (or any PDF viewer) can read.
The builder stays usable after saving, so more pages can be appended and saved
again.

```js
import init, { PdfBuilder, open } from 'pdf2-wasm';

await init();
const builder = new PdfBuilder();
builder.addPage(612, 792, 'BT /F1 24 Tf 72 700 Td (Hello, PDF 2.0) Tj ET');
builder.setInfoFields({
  title: 'Hello',
  author: 'Ada',
  creationDate: 'D:20261221120000Z',
});
const doc = open(builder.save());
doc.text(0); // "Hello, PDF 2.0"
doc.renderPageToCanvas(0, 1.5, canvasElement);
```

- `new PdfBuilder()` starts an empty document; `builder.addPage(width, height, content?)`
  appends a page. `width` and `height` are in points and default to US Letter
  (`612 × 792`); both must be finite, positive and at most `14400` points
  (PDF 2.0's 200-inch page limit). `content` is a page content stream as a
  UTF-8 string or `Uint8Array` and may be omitted for a blank page. Each page
  shares a built-in `/F1` Helvetica (`WinAnsiEncoding`) font, so content can
  draw text without its own font resources. `builder.pageCount()` reports the
  pages appended so far.
-   `builder.addTextPage(width, height, items)` appends a page of plain Unicode
  text. `items` is an array of `{ text, x, y, size }` objects (`x`/`y` in
  points, `y` on the baseline). WinAnsi-only lines use the built-in Helvetica
  face; other lines embed generated Type 3 glyphs from the bundled GNU Unifont
  BMP table with `/ToUnicode` and `/ActualText`, so Russian, Chinese,
  Japanese, Arabic, Hindi and other BMP scripts render and extract in logical
  order without a caller-provided font. Malformed items, non-finite
  coordinates, non-positive sizes and over-limit text throw; the demo's
  **Multilingual** sample exercises five scripts on one page.
  `unicodeTextWidth(text, size)` returns the shaped advance width in points
  used by that authoring path (CJK and Devanagari full-em glyphs included).
- `builder.addImagePage(format, width, height, data, pageWidth?, pageHeight?,
  placement?)` appends a page drawing one image. `format` is `'rgb'`, `'gray'`
  or `'jpeg'`; `width` and `height` are the image's pixel dimensions (required
  for JPEG too); `data` is a `Uint8Array` of RGB8 pixels, Gray8 samples or an
  encoded JPEG file. `pageWidth`/`pageHeight` default to US Letter and
  `placement` is `[x0, y0, x1, y1]` in page user space (`null`/omitted fills
  the page box). RGB8 and Gray8 data must be exactly `width × height × 3` or
  `width × height` bytes; mismatches, bad dimensions, empty JPEG data and
  non-finite boxes throw and leave the builder unchanged.
- Info fields: `setInfoFields({title, author, subject, keywords, creator,
  producer, creationDate, modDate})` updates the trailer's `/Info` dictionary
  (`modificationDate` is accepted as an alias for `modDate`), and the matching
  `setTitle`, `setAuthor`, `setSubject`, `setKeywords`, `setCreator`,
  `setProducer`, `setCreationDate` and `setModDate` methods set one field at a
  time. A string sets a field, `null` clears it and an omitted key is left
  unchanged. Dates are PDF date strings (`D:YYYYMMDDHHmmSSOHH'mm'`, with or
  without the `D:` prefix). Unknown keys, wrong value types, non-object
  arguments and invalid dates throw a JavaScript error and leave the builder
  unchanged.
- Viewer preferences: `setViewerPreferences(object)` writes the catalog's
  `/ViewerPreferences` using the same field names `viewerPreferences()`
  returns (`hideToolbar`, `hideMenubar`, `hideWindowUI`, `fitWindow`,
  `centerWindow`, `displayDocTitle`, `directionRightToLeft`,
  `printScalingNone`, `pickTrayByPdfSize`, plus optional string modes
  `nonFullScreenPageMode` and `duplex`); `clearViewerPreferences()` removes the
  dictionary. Omitted flags are false, `null` clears a name mode, and unknown
  keys, wrong types, empty or over-long names throw without changing the
  builder.
- Page labels: `setPageLabels([{start, style?, prefix?, first?}])` replaces
  the catalog's `/PageLabels` number tree; `start` is zero-based, `style` is
  `D`/`R`/`r`/`A`/`a`, `prefix` is the optional label text and `first` is the
  positive starting number (default 1). Ranges must be non-empty, sorted
  against the pages added so far with unique starts, and within the 4096-range
  and 4096-byte prefix limits; `clearPageLabels()` removes the tree. Refusals
  throw and leave earlier labels unchanged.
- Outlines: `setOutlines(entries)` builds the catalog's `/Outlines` tree using
  the same JSON shape as the editing `setOutlines` and the CLI `set-outlines`
  command (one-based `page`, optional `destination` views, `open`/`bold`/
  `italic` flags and nested `children`); an empty array or `clearOutlines()`
  removes it. Out-of-range pages and malformed trees throw without changing the
  builder.
- Page geometry and catalog modes: `setPageRotation(index, degrees)` sets a
  page's clockwise `/Rotate` (a multiple of 90, normalised into `0..360`), and
  `setPageMediaBox`, `setPageCropBox`, `setPageTrimBox`, `setPageBleedBox` and
  `setPageArtBox` take `[x0, y0, x1, y1]` finite coordinates for zero-based
  page `index`. `setDocumentPageMode(mode)` and
  `setDocumentPageLayout(layout)` set the catalog entries, with `null` clearing
  them; unknown names, out-of-range pages and malformed rectangles throw and
  leave the builder unchanged.
- Attachments and associated files: `attachFile(name, data, description?)`
  embeds a file in `/Names /EmbeddedFiles`; `attachFileWithRelationship`
  also writes `/AFRelationship`. `attachFileToPage(index, name, data,
  description?, relationship?)` additionally associates it with a zero-based
  page through `/AF`. Names are validated and unique, and the 4096-entry caps
  throw without changing the builder.
- PDF 2.0 page metadata: `setPageMeasurement(index, measurement)` /
  `clearPageMeasurement(index)` write or remove a rectilinear `/Measure`
  (`{subtype, scaleRatio?}`); `setPageGeospatial` / `clearPageGeospatial`
  round-trip `/GEO` measures; `setPagePiece(index, application, data)` /
  `clearPagePiece(index, application)` write or remove `/PieceInfo` entries
  (`data` is `{lastModified?, private?}` or a direct `/Private` value).
- Named destinations: `setNamedDestinations([{name, destination} | {name, page}])`
  writes the catalog's `/Names /Dests` name tree, using the same one-based
  destination shape as `setOutlines` (flat `page` means `/Fit`);
  `clearNamedDestinations()` removes it. Empty or duplicate names,
  out-of-range pages and malformed destinations throw and leave the builder
  unchanged.
- Catalog metadata and actions: `setRequirements(requirements)` /
  `clearRequirements()`, `setDocumentLanguage(tag)` /
  `clearDocumentLanguage()`, `setMarked(on)`, and
  `setOpenActionPage(index)` / `setOpenActionUri(uri)` /
  `setOpenActionDestination(name)` / `clearOpenAction()` author the matching
  catalog entries; an open-action destination must name a destination the
  builder authored. Invalid values and out-of-range pages throw and leave the
  builder unchanged.
- XMP metadata: `setMetadata(xmp)` replaces the catalog's packet with a string
  or `Uint8Array` of at most 1 MiB; `null`, `undefined` or `clearMetadata()`
  restore the default `pdf:Producer="pdf2"` packet. `save()` writes the
  complete PDF 2.0 file, including any Info fields, as a `Uint8Array`; a failed
  call leaves the builder intact and `PdfDocument` rendering or editing works
  on the returned bytes.
- Encryption: `encrypt(userPassword, ownerPassword, permissions)` makes
  `save()` write a PDF 2.0 `/V 5 /R 6` AES-256 file. Passwords are strings or
  `Uint8Array`s (`null`, `undefined` or `''` are empty, and an empty user
  password lets the file open without a password), and `permissions` is the
  signed 32-bit `/P` mask (`4` print, `8` modify, `16` copy, `32` annotate,
  `256` fill forms, `512` accessibility, `1024` assemble, `2048` high-quality
  print; decoded by `doc.permissions()`). Open the result with
  `open(bytes, password)` using either password; a wrong password or invalid
  argument throws without changing the builder. Encrypted saves are
  deterministic and the builder stays usable afterwards.
- Linearized output: `saveLinearized()` returns a classic-xref Annex F PDF 2.0
  file as a `Uint8Array` with a `/Linearized` dictionary, applying the same XMP
  metadata and `/Info` overlay as `save()`; `open(bytes).isLinearized()`
  reports it and the builder stays usable afterwards. Only single-page
  documents, or multi-page documents whose page-owned object graphs are fully
  private, are written: an empty builder, cross-page shared objects (including
  the shared `/F1` font after two `addPage()` calls) and features needing
  conditional hint tables (Info fields, outlines, forms, attachments, page
  labels, named destinations) throw a JavaScript error and leave the builder
  unchanged.

## Layers (optional content)

`layers()` lists the optional-content groups the document declares; each entry's
`visibleByDefault` is the group's visibility under the document's default `/D`
configuration. `id` is `"<object number> <generation>"` and `objectNumber` is
the number alone. `usage` is `null` when the group carries no `/Usage`
dictionary, otherwise `{viewState, printState, exportState, creatorInfo,
language, pageElement}`: each state is `"ON"` or `"OFF"` (absent states read as
`"ON"`), and `creatorInfo` is `null` or `{creator, producer, creationDate}`.
Only `/View /ViewState` affects `visibleByDefault` and screen rendering;
`Print` and `Export` states do not hide a layer from viewing.

The two `…WithLayers` render calls accept `overrides` as `null`, `undefined`, or
an ordered array of rules. Each rule gives exactly one of `name` (a declared
group's `/Name`) or `id` (an object number or an `id` string from `layers()`),
plus a boolean `visible`:

```js
const hidden = doc.layers().find((layer) => layer.name === 'Hidden Layer');
// Later rules win; groups no rule names keep the default configuration.
const pixels = doc.renderPageWithLayers(0, 1.5, [{ name: hidden.name, visible: true }]);
doc.renderPageToCanvasWithLayers(0, 1.5, canvasElement, [{ id: hidden.id, visible: true }]);
```

An empty array, `null` or `undefined` renders exactly like `renderPage` /
`renderPageToCanvas`. Unknown layer names or ids, malformed rules, an
out-of-range page and a non-positive or non-finite scale throw a JavaScript
error before anything is drawn (and leave the document and canvas unchanged).
Decoded images stay shared through the document's image cache, so layer toggles
reuse decoded bitmaps just like a zoom or a re-render.

## Editing

Every editing method leaves the `PdfDocument` untouched and returns the complete
incrementally updated PDF as a `Uint8Array`; open the returned bytes to chain
edits or render the result.

- Annotations: `addLinkAnnotation(index, rect, targetPage)`,
  `addUriLinkAnnotation(index, rect, uri)`,
  `addNamedDestinationLinkAnnotation(index, rect, name)`,
  `addHighlightAnnotation(index, rect, color, contents?)`,
  `addUnderlineAnnotation(index, rect, color, contents?)`,
  `addStrikeoutAnnotation(index, rect, color, contents?)`,
  `addTextAnnotation(index, rect, contents, color)`,
  `addFreeTextAnnotation(index, rect, contents, fontSize, color)`,
  `addSquareAnnotation(index, rect, stroke, fill?, width)`,
  `addCircleAnnotation(index, rect, stroke, fill?, width)`,
  `addLineAnnotation(index, start, end, color, width)`,
  `removePageAnnotation(index, annotationIndex)`,
  `clearPageAnnotations(index)`, and `flattenPageAnnotations(index)`.
  `pageTextAnnotationStates(index)` reads each Text annotation's `/Name` icon
  and `/Open` state as `{icon, open}` (`null` for non-Text annotations), and
  `setTextAnnotationState(index, annotationIndex, state)` sets an allowed
  icon from `Comment`, `Key`, `Note`, `Help`, `NewParagraph`, `Paragraph` or
  `Insert` with `open`, or clears both entries with `null`. Rectangles are
  `[x0, y0, x1, y1]`, points are `[x, y]`, colours are `[r, g, b]` in
  `0..=1`, and `fill` is `null` or a colour.
- Page content: `appendPageContent(index, content)`,
  `prependPageContent(index, content)`, `replacePageContent(index, content)`
  (content is a string or `Uint8Array`), and `clearPageContent(index)`.
 - Unicode text pages: `addTextPage(width, height, items)` appends a plain
  Unicode text page to an opened document and returns updated PDF bytes.
  `width`/`height` default to US Letter (`612 × 792`); `items` is an array of
  `{ text, x, y, size }` objects (the same shape `PdfBuilder.addTextPage`
  accepts). WinAnsi-only lines use Helvetica; other scripts embed generated
  Type 3 glyph fonts with `/ToUnicode` and `/ActualText`. Malformed items,
  non-finite coordinates, non-positive sizes or over-limit text throw, leaving
  the receiver untouched.
- Image pages: `addImagePage(format, width, height, data, pageWidth?,
  pageHeight?, placement?)` appends an RGB8, Gray8 or JPEG image page to an
  opened document and returns updated PDF bytes. It takes the same arguments as
  `PdfBuilder.addImagePage`; `width`/`height` are image pixel dimensions and
  `placement` is `[x0, y0, x1, y1]` (omitted fills the page box). Invalid
  dimensions, mismatched RGB8/Gray8 lengths, empty JPEG bytes and non-finite
  boxes throw, leaving the receiver untouched.
- Forms: `fillText(field, value, needAppearances?)` fills a text or choice
  field, `setChoice(field, values, needAppearances?)` selects one option from
  a string or an array of export/display strings (arrays need multi-select),
  `setButton(field, state)` chooses a button appearance, and
  `regenerateFormAppearances()` rebuilds every text and choice widget
  appearance. `formFields()` reports every selected choice value in `values`
  (including multi-select) beside the first value in `value`, and button
  fields carry `states`, their `/AP /N` appearance state names.
  `exportFormData()`/`importFormData(data, needAppearances?)` use the CLI JSON
  shape; `exportFormDataFdf()` returns bounded FDF 1.2 bytes and
  `importFormDataFdf(bytes, needAppearances?)` applies them atomically, refusing
  malformed, truncated, unknown-key, unknown-field and over-limit input.
  `setOutlines(entries)` / `clearOutlines()` replace or remove the bookmark
  tree. `entries` follows the CLI `set-outlines` JSON schema:
  `title`, optional `destination` (`page` is one-based; `view` is `fit`,
  `fit-h`, `fit-v`, `fit-r` or `xyz` with `top`/`left`/`zoom`/`rect`),
  `open`, `bold`, `italic` and nested `children`; a flat one-based `page` is
  accepted as shorthand for a `fit` destination.
- Optional-content usage: `setOptionalContentGroupUsage(id, usage)` sets or
  clears one declared group's `/Usage` dictionary and returns updated PDF
  bytes. `id` is an `"<object number> <generation>"` string or object number;
  `usage` has optional `viewState`/`printState`/`exportState` (`"ON"` default
  or `"OFF"`), `creatorInfo` (`{creator, producer?, creationDate?}`),
  `language` and `pageElement`, or is `null`/`undefined` to clear `/Usage`.
  Other keys of the group dictionary are preserved; an undeclared group,
  unknown state, missing `creatorInfo.creator`, non-string value or text past
  4096 bytes throws and leaves the document unchanged.
- PDF 2.0 metadata: `setPageMeasurement(index, measurement)` /
  `clearPageMeasurement(index)` (measurement is `{subtype, scaleRatio?}`),
  `setPageGeospatial(index, geospatial)` / `clearPageGeospatial(index)`
  (geospatial matches the `geospatial` getter),
  `annotationMeasure(index, annotationIndex)` /
  `annotationGeospatial(index, annotationIndex)` read one annotation's
  `/Measure`, and `setAnnotationMeasure(index, annotationIndex, measurement)` /
  `clearAnnotationMeasure(index, annotationIndex)` /
  `setAnnotationGeospatial(index, annotationIndex, geospatial)` write or clear
  it using the same object shapes (`null` clears an annotation measure, or
  only its `/GEO` kind for `setAnnotationGeospatial`), preserving the page
  measure and unrelated annotation keys,
  `setRequirements(requirements)` / `clearRequirements()` (an array of
  `{requirementType?, subtype, version?, info?}`), and
  `setPagePiece(index, application, data)` /
  `clearPagePiece(index, application)`. `data` is `{lastModified?, private?}`
  or any JSON-compatible value (or `Uint8Array`) stored directly as
  `/Private`; `clearPagePiece` removes that application entry.
- Page metadata: `setPageDuration(index, seconds)`,
  `setPageTransition(index, style, duration)`, `setPageUserUnit(index, unit)`,
  and `setPageTabOrder(index, order)`.
- Named destinations: `setNamedDestinations(entries)` replaces the catalog's
  named destinations using the same `{name, destination}` / `{name, page}`
  shape as `PdfBuilder.setNamedDestinations` (an empty array clears), and
  `setOpenActionDestination(name)` points `/OpenAction` at an existing named
  destination.
- Attachments: `attachFile(name, data, description?)`,
  `attachFileWithRelationship(name, data, description?, relationship?)`,
  `attachFileToPage(index, name, data, description?, relationship?)`,
  `updateAttachment(name, data, description?, relationship?)`,
  `removePageAttachment(index, name)`, and `removeAttachment(name)`.

Rendering covers paths and curves, fills (non-zero and even-odd), strokes with
caps, joins, the miter limit and dash phases, clips, transforms, `/MediaBox`
origins, `/Rotate`, text through simple-font encodings with `/Widths` (embedded
TrueType and CFF via `skrifa`/`read-fonts`, a dedicated Type 1 PFB reader, and
a built-in base-14 fallback otherwise), and `/Image` XObjects (DeviceGray/RGB/CMYK,
`/Indexed`, `/ICCBased`, `/Decode`). Type 0 and Type 3 fonts render when their
programs and CMaps are available; unsupported cases are reported rather than
faked. [`docs/RENDERING.md`][rendering] has the clause-by-clause matrix.

## Packages

- npm: `pdf2-wasm` — this package: `pdf2_wasm.js`, `pdf2_wasm.d.ts`,
  `pdf2_wasm_bg.wasm`, README and the two licences, nothing else.
- crates.io: [`pdf2-wasm`][crate] — the Rust crate it is built from.
- Demo: <https://pdf2-rs.github.io/pdf2/> renders the crate's own fixtures, with
  page navigation, zoom, a password field for the encrypted sample, and a Layers
  panel that toggles optional-content groups when a document declares them.

## Building from source

The package is built by `cargo xtask wasm-package` from the workspace root: it
runs `cargo build` for `wasm32-unknown-unknown`, `wasm-bindgen --target web`
into `pkg/`, copies the manifest, README and licences beside the output, and
then checks the result (API smoke test, package contents, size budget). The
`wasm-bindgen` CLI must match the `wasm-bindgen` dependency exactly — the
bindgen schema is not compatible across versions.

## Licence

Unlicense OR MIT. The full texts ship with the package as `LICENSE-UNLICENSE`
and `LICENSE-MIT`.

[`pdf2`]: https://crates.io/crates/pdf2
[crate]: https://crates.io/crates/pdf2-wasm
[rendering]: https://github.com/pdf2-rs/pdf2/blob/main/docs/RENDERING.md

## The demo

<https://pdf2-rs.github.io/pdf2/> is this package driving a page: it opens bundled
samples, pages, zooms, extracts text and reports what a page could not draw. It
also edits AcroForm fields — text, multiline and comb fields, checkboxes and
single- or multi-select choices — rebuilds their appearances, and creates a new
PDF 2.0 document with the **New PDF** dialog, optionally adding editable form
fields to the first page. Everything stays in the tab until **Download** is used.

The samples are outputs of `cargo xtask wasm-package`, not committed files, and
they follow the library's own fixtures so the demo cannot show a stale build.
Since 1.2 they include a CID-keyed **CFF** program drawn from its charstrings, a
revision-4 **AES-128** file opened with the password field, a page whose visible
box is its **`/CropBox`** at its **`/UserUnit`** scale, and a **Shift-JIS** page
whose text exists only through the predefined CMap — the four things that release
added. `cff.pdf` and `cjk.pdf` come from the pdf.js corpus (Apache-2.0); the
attribution travels with them in `demo/samples/NOTICE.md`.
