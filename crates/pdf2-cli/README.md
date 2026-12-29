# pdf2-cli

Command-line front end for the [`pdf2`](https://crates.io/crates/pdf2) crate:
inspect PDF 2.0 files from a shell. The binary is called `pdf2` and has no
dependencies of its own.

```sh
cargo install pdf2-cli
pdf2 info document.pdf
```

## Commands

| Command | Prints |
| --- | --- |
| `pdf2 info <file>` | document version, page count, encryption-handler details (`--json`), and metadata state |
| `pdf2 pages <file>` | every page: object id, media box, crop box, rotation, content stream ids |
| `pdf2 layers <file>` | optional-content groups: id, name, intents, default visibility and `/Usage` states and metadata |
| `pdf2 images <file> [--page <n> \| --all] [--extract <index> --out <path>]` | image XObjects and inline images used by the selected pages, or one image's extracted bytes |
| `pdf2 page-thumbnail <file> --page <n> [--out <path>] [--json]` | read a page `/Thumb` thumbnail's metadata, or extract its payload to `--out` |
| `pdf2 fonts <file> [--page <n> \| --all] [--extract <name> [--out <path>]]` | font resources used by the selected pages, or one font's decoded embedded program |
| `pdf2 text <file> [--page <n> \| --all]` | extracted text, page 1 unless told otherwise |
| `pdf2 check <file>` | opens, decodes and extracts every page and reports what failed |

### Editing commands

Each editing command reads `<file>`, applies one incremental update and writes
the result to `--out <path>`. The input is read completely before `--out` is
written, so `--out` may name the input file; the write is a single
`std::fs::write` and is not an atomic rename, so keep a copy when replacing the
only original. Encrypted inputs use `--password <pw>` like the read commands.

| Command | Effect |
| --- | --- |
| `pdf2 fill <file> <field> <value> --out <path> [--need-appearances]` | set a text or choice field value |
| `pdf2 export-form-data <file> [--format json\|fdf] [--out <data-file>] [--password <pw>] [--json]` | export form field names, kinds, values, defaults and choices as JSON (default) or FDF |
| `pdf2 import-form-data <file> <data-file> [--format json\|fdf] --out <path> [--need-appearances \| --no-appearances]` | import form field values from JSON or FDF atomically |
| `pdf2 set-choice <file> <field> (--clear \| <value>...) [--need-appearances \| --no-appearances] --out <path> [--json]` | select choice field options, or clear the value |
| `pdf2 regenerate-form-appearances <file> --out <path> [--json]` | rebuild text and choice widget appearances |
| `pdf2 set-button <file> <field> <state> --out <path>` | choose a button appearance state |
| `pdf2 set-default <file> <field> <value> --out <path>` | set a field's default `/DV` value |
| `pdf2 set-field-flag <file> <field> --flag <name> [--off] --out <path>` | set or clear one `/Ff` flag |
| `pdf2 attach <file> <name> <payload> --out <path> [--description <text>]` | embed a file in `/EmbeddedFiles` |
| `pdf2 update-attachment <file> <name> <payload> [--description <text>] [--relationship <name>] --out <path> [--json]` | replace an attachment's payload; absent metadata options clear `/Desc` or `/AFRelationship` |
| `pdf2 remove-attachment <file> <name> --out <path> [--json]` | remove an embedded file and its catalog/page `/AF` associations |
| `pdf2 remove-page-attachment <file> --page <n> --name <name> --out <path> [--json]` | remove one page's `/AF` association, keeping the embedded file |
| `pdf2 set-outlines <file> --outlines <json-file> --out <path> [--json]` | replace the bookmark tree |
| `pdf2 set-box <file> --page <n> --box <name> --rect <x0> <y0> <x1> <y1> --out <path>` | set one page box |
| `pdf2 rotate <file> --page <n> --degrees <d> --out <path>` | set one page's `/Rotate` |
| `pdf2 set-page-labels <file> (--start <n> [--style <D\|R\|r\|A\|a>] [--prefix <text>] [--first <n>] \| --ranges <json-file>) --out <path> [--json]` | write one `/PageLabels` range or a JSON array of ranges |
| `pdf2 set-metadata <file> <xmp-file> --out <path>` | replace the catalog XMP packet |
| `pdf2 set-metadata-fields <file> --title ... --out <path> [--json]` | update structured XMP fields |
| `pdf2 set-info <file> --title ... --out <path>` | update trailer `/Info` fields |
 | `pdf2 add-page <file> [--content <stream>] --out <path>` | append a page |
 | `pdf2 add-text-page <file> (--text <string>... \| --lines <json-file>) [--size <points>] [--width <points>] [--height <points>] --out <path>` | append a Unicode text page (WinAnsi Helvetica, or generated Type 3 fonts with `/ActualText`) |
 | `pdf2 add-image-page <file> --image <path> --format <rgb\|gray\|jpeg> --width <n> --height <n> [--rect x,y,w,h] --out <path>` | append a page drawing one RGB8, Gray8 or JPEG image (`--rect` places it at `x,y` with size `w,h`; omitted fills the inherited page box) |
 | `pdf2 remove-page <file> --page <n> --out <path>` | delete a page |
 | `pdf2 add-link <file> --page <n> --rect <x0> <y0> <x1> <y1> (--uri <uri> \| --dest-page <n> [--fit \| --xyz <left> <top> <zoom>] \| --named-dest <name>) --out <path>` | add a URI, GoTo or named-destination link annotation |
 | `pdf2 add-annotation <file> --page <n> --kind <kind> --rect <x0> <y0> <x1> <y1> [--contents <text>] [--icon <Comment\|Key\|Note\|Help\|NewParagraph\|Paragraph\|Insert>] [--open] [--parent <n>] [--color <r> <g> <b>] [--title <text>] [--subject <text>] [--opacity <f>] [--unique-name <text>] [--modified <date>] [--created <date>] [--blend-mode <name>] [--interior-color <r> <g> <b>] [--border-style <S\|D\|B\|I>] [--border-width <f>] --out <path>` | add a markup, text, shape, line or popup annotation |
 | `pdf2 remove-annotation <file> --page <n> --index <n> --out <path>` | remove one annotation by its one-based index |
 | `pdf2 clear-annotations <file> (--page <n> \| --all) --out <path>` | remove every annotation from one page or all pages |
 | `pdf2 flatten-annotations <file> (--page <n> \| --all) --out <path>` | fold visible annotation appearances into page content |
 | `pdf2 set-requirements <file> --requirements <json-file> --out <path> [--json]` | replace catalog `/Requirements` from JSON |
 | `pdf2 clear-requirements <file> --out <path> [--json]` | remove catalog `/Requirements` |
 | `pdf2 set-measurement <file> --page <n> --measure <json-file> --out <path> [--json]` | write a page rectilinear `/Measure` |
 | `pdf2 clear-measurement <file> --page <n> --out <path> [--json]` | remove a page `/Measure` |
 | `pdf2 set-geospatial <file> --page <n> --geospatial <json-file> --out <path> [--json]` | write a page geospatial `/GEO` measure |
| `pdf2 clear-geospatial <file> --page <n> --out <path> [--json]` | remove a page geospatial `/Measure` |
| `pdf2 set-page-viewports <file> --page <n> --viewports <json-file> --out <path> [--json]` | replace a page's `/VP` viewport array from JSON |
| `pdf2 clear-page-viewports <file> --page <n> --out <path> [--json]` | remove a page's `/VP` viewport array |
| `pdf2 set-annotation-details <file> --page <n> --index <m> --spec <json-file> --out <path> [--json]` | set annotation `/RD`, FreeText or Redact details, or rectilinear/geospatial `/Measure` from JSON |
 | `pdf2 set-piece-info <file> --page <n> --application <name> --data-file <path> [--last-modified <date>] --out <path> [--json]` | write one `/PieceInfo` application entry |
 | `pdf2 clear-piece-info <file> --page <n> [--application <name>] --out <path> [--json]` | remove one `/PieceInfo` application, or all page entries |
| `pdf2 replace-page-content <file> --page <n> --content-file <path> --out <path> [--json]` | replace a page's `/Contents` with one content stream read from `--content-file` |
| `pdf2 append-page-content <file> --page <n> --content-file <path> --out <path> [--json]` | append one content stream from `--content-file` after a page's `/Contents` |
| `pdf2 prepend-page-content <file> --page <n> --content-file <path> --out <path> [--json]` | prepend one content stream from `--content-file` before a page's `/Contents` |
| `pdf2 clear-page-content <file> --page <n> --out <path> [--json]` | remove a page's `/Contents` while keeping its boxes and resources |
| `pdf2 set-page-thumbnail <file> --page <n> --width <n> --height <n> <rgb-file> --out <path> [--json]` | attach a Flate `/DeviceRGB` 8-bit `/Thumb` thumbnail from raw RGB8 bytes |
| `pdf2 clear-page-thumbnail <file> --page <n> --out <path> [--json]` | remove a page's `/Thumb` thumbnail |
| `pdf2 set-viewer-preferences <file> --preferences <json-file> --out <path> [--json]` | replace catalog `/ViewerPreferences` from JSON |
| `pdf2 clear-viewer-preferences <file> --out <path> [--json]` | remove catalog `/ViewerPreferences` |
| `pdf2 clear-page-labels <file> --out <path> [--json]` | remove the catalog `/PageLabels` tree |
| `pdf2 set-page-mode <file> --mode <name\|none> --out <path> [--json]` | set or clear catalog `/PageMode` |
| `pdf2 set-page-layout <file> --layout <name\|none> --out <path> [--json]` | set or clear catalog `/PageLayout` |
| `pdf2 set-language <file> --language <tag> --out <path> [--json]` | set catalog `/Lang` |
| `pdf2 clear-language <file> --out <path> [--json]` | remove catalog `/Lang` |
| `pdf2 set-marked <file> [--off] --out <path> [--json]` | set or clear `/MarkInfo /Marked` |
| `pdf2 set-named-destinations <file> --destinations <json-file> --out <path> [--json]` | replace catalog named destinations from JSON |
| `pdf2 set-optional-content-default <file> --configuration <json-file> --out <path> [--json]` | replace the `/OCProperties /D` configuration (optionally its layout entries) |
| `pdf2 edit-document-organization <file> --spec <json-file> --out <path> [--json]` | write document parts, threads, optional-content groups and named configurations with layout entries |
| `pdf2 clear-named-destinations <file> --out <path> [--json]` | remove catalog named destinations |
| `pdf2 set-open-action <file> (--uri <uri> \| --page <n> \| --dest <name>) --out <path> [--json]` | point `/OpenAction` at a URI, page or named destination |
| `pdf2 set-optional-content-group-usage <file> --id <id> (--usage <json-file> \| --clear) --out <path> [--json]` | set or clear one declared optional-content group's `/Usage` dictionary |
| `pdf2 clear-open-action <file> --out <path> [--json]` | remove catalog `/OpenAction` |

#### Annotation commands

All page numbers count from 1. `remove-annotation --index <n>` also counts
from 1: it selects the nth annotation in the page's `/Annots` order, the same
order `pdf2 annotations` prints for that page.

- `add-link` takes `--rect x0 y0 x1 y1` and one of `--uri <uri>`,
  `--dest-page <n>` or `--named-dest <name>`. A destination page uses `/Fit`
  by default (also accepted explicitly as `--fit`), or `/XYZ` when
  `--xyz <left> <top> <zoom>` is given; each XYZ value is a number or `null`
  to leave that coordinate unchanged. `--fit` and `--xyz` require
  `--dest-page` and cannot be combined. `--named-dest` writes the name as the
  link's `/Dest` string and needs no view options.
- `add-annotation` takes `--kind` one of `highlight`, `underline`,
  `strikeout`, `text`, `freetext`, `square`, `circle`, `line`, `caret`,
  `redact` or `popup`, and
  `--rect x0 y0 x1 y1`. For every kind except `line` the rectangle must have
  positive width and height after normalising (inverted corners are accepted);
  for `line`, `(x0, y0)` and `(x1, y1)` are the endpoints and must differ.
  `--contents`, `--title` and `--subject` set the matching annotation strings;
  `--color r g b` sets three `0..=1` components and `--opacity f` sets `/CA`
  in `0..=1`. Defaults: yellow for `highlight` and `text`, red for `underline`
  and `strikeout`, black for the others; free text is drawn at 12 pt and shapes
  and lines use a 1 pt stroke. `--unique-name` sets `/NM`, `--modified` sets
  `/M` and `--created` sets `/CreationDate` (both valid PDF dates),
  `--blend-mode` sets `/BM` (one of the 16 standard
  blend mode names), `--interior-color r g b` sets `/IC`, and
  `--border-style S|D|B|I` / `--border-width f` set `/BS /S` and `/BS /W`.
  For `--kind text`, `--icon <name>` sets the `/Name` icon (`Comment`, `Key`,
  `Note`, `Help`, `NewParagraph`, `Paragraph` or `Insert`, default `Note`) and
  `--open` sets `/Open true` (default `false`); other kinds refuse both
  options. `--kind popup` needs `--parent <n>` naming one-based annotation
  position on the page, writes the reciprocal `/Popup` and `/Parent` links,
  and accepts `--open` (default `false`).
- `remove-annotation` removes one entry from a page's `/Annots`; a page or
  index that does not exist is an input error (exit 2).
- `clear-annotations` takes either `--page <n>` or `--all` and removes the
  `/Annots` entry of the selected page(s).
 - `flatten-annotations` takes either `--page <n>` or `--all` and folds each
   visible annotation's normal appearance into the selected page's content,
   removing the flattened `/Annots` entries and reporting how many were
   flattened; annotations without a usable appearance (such as bare links) are
   left in place, and flattening the same pages again reports 0.
- `set-annotation-properties` accepts `"textState": {"icon": "<name>", "open":
  <bool>}` (or `null` to clear) for a Text annotation, `"creationDate":
  "<date>"` (or `null` to clear) for any annotation's `/CreationDate`, and
  `"line": {"start": [x, y], "end": [x, y], "leaderLength": <n>,
  "leaderExtension": <n>, "leaderOffset": <n>, "caption": <bool>,
  "captionPosition": "Inline"|"Top", "captionOffset": [x, y]}` for a Line
  annotation's `/L` geometry and Table 178 options (omitted options clear their
  keys), plus `"appearanceState": "<name>"` (or `null` to clear) to select a
  stream entry of the annotation's `/AP /N` state dictionary; unknown icons,
  non-Text/non-Line targets, malformed dates, missing appearance states, invalid
  line values and bad fields are refused with exit 2 and no output.

Invalid rectangles, colours, opacity values, kinds, page numbers and unknown
options are refused with exit 1 before the input is written; an unreadable or
wrongly decrypted input, or a page/index past the end, exits 2. `--out` is
only written after the update is built, so a refusal leaves it untouched.

### Named destinations

`set-named-destinations` takes a UTF-8 JSON file containing an array of
destination objects (an empty array, or `clear-named-destinations`, removes
named destinations). Unknown fields, duplicate fields, wrong types and values
the library refuses are input errors (exit 2) and leave `--out` untouched. The
tree is written as `/Names /Dests` and replaces any legacy `/Dests`
dictionary while preserving unrelated `/Names` trees.

```json
[
  {"name": "start", "destination": {"page": 1, "view": "fit"}},
  {"name": "end", "page": 2},
  {"name": "zoom", "destination": {"page": 2, "view": "xyz", "left": 10, "top": 20, "zoom": 1.5}}
]
```

Each object carries a unique non-empty `name` and either a `destination`
object using the same `page`/`view` schema as `set-outlines`, or a flat
one-based `page` shorthand for `/Fit`. Names must be unique within the call,
pages must exist, and at most 4096 destinations may be written.
`set-open-action --dest <name>` accepts an existing named destination, and
`add-link --named-dest <name>` adds a link annotation targeting one.

### `set-page-labels` JSON schema

`--ranges` names a UTF-8 JSON file containing an array of `{start, style?,
prefix?, first?}` objects matching the range entries `page-label-ranges --json`
prints (and accepts no other fields). `start` is the zero-based first page
index (required); `style` is `D`, `R`, `r`, `A` or `a`; `prefix` is the `/P`
label prefix text; `first` is the positive `/St` first number (default `1` when
omitted or `null`).
An empty array, duplicate starts, starts past the last page, unknown fields or
styles, duplicate fields, wrong types, a zero `first` and a prefix over 4096
bytes are refused with exit code 2 and no output. `--ranges` cannot be combined
with `--start`, `--style`, `--prefix` or `--first` (usage error, exit 1). The
single-range flags remain unchanged, and `--json` prints
`{"file":...,"out":...,"ranges":N}`.

```json
[
  {"start": 0, "style": "D", "prefix": "Cover"},
  {"start": 1, "style": "r", "prefix": "p-", "first": 3}
]
```

### `set-outlines` JSON schema

`--outlines` names a UTF-8 JSON file containing an array of bookmark objects
(an empty array removes `/Outlines`). Unknown fields, duplicate fields and
wrong types are refused with exit code 2 and no output file.

```json
[
  {
    "title": "Chapter 1",
    "destination": {"page": 1, "view": "fit"},
    "open": true,
    "bold": true,
    "italic": false,
    "children": [
      {
        "title": "Section 1.1",
        "destination": {"page": 2, "view": "xyz", "left": 10, "top": 150, "zoom": 1.5}
      }
    ]
  }
]
```

- `title` (string, required) is the bookmark text.
- `destination` (object, optional) has `page` (1-based page number, required)
  and `view` (default `fit`):
  - `fit` — `/Fit`, no extra fields;
  - `fit-h` — `/FitH`, optional `top` number;
  - `fit-v` — `/FitV`, optional `left` number;
  - `fit-r` — `/FitR`, required `rect` as `[left, bottom, right, top]`;
  - `xyz` — `/XYZ`, optional `left`, `top` and `zoom` numbers.
  View coordinates and `zoom` may be `null` (the `/XYZ` default of "unchanged").
- A flat `page` (positive integer) is shorthand for `{"page": n, "view": "fit"}`;
  giving both `page` and `destination` is refused.
- `open`, `bold` and `italic` (booleans, default `false`) map to the bookmark's
  `/F` flags; `children` (array, default `[]`) nests the same object shape.
- `colour` (array of three numbers in `0..=1`, or `null`) writes the item's
  `/C` title colour; omitting it or giving `null` leaves the viewer default
  black without a `/C` entry.

Example:

```sh
pdf2 set-outlines book.pdf --outlines bookmarks.json --out book-edited.pdf
```

### Form data

`export-form-data` writes the stable JSON shape `{"fields":[...]}` whose
objects carry `name`, `kind` (`Tx`, `Btn`, `Ch` or `Sig`), `value`, `values`
(choice selections), `default` and `choices` (`export`/`display` pairs). Write
it to a file with `--out <data-file>`, or print it with `--json`.
`import-form-data` reads that shape and applies values by field name; a
read-only field accepts its current value unchanged as a no-op and refuses any
other value, and unknown names, wrong kinds or bad choices roll back the whole
import. Usage errors exit 1; JSON and field refusals exit 2 and write no output.

`--format fdf` (on both commands; default `json`) selects the bounded FDF 1.2
subset: a `%FDF-1.2` document with one `/FDF /Fields` array whose field
dictionaries carry `/T` (name), `/FT` (kind), optional `/V` (value; a name for
buttons and a string array for multi-select choices), `/DV`, `/Opt` choices and
`/I` selected indices. `export-form-data --format fdf` requires `--out`;
`import-form-data --format fdf` refuses malformed, truncated, unknown-key,
unknown-field and over-limit input atomically without writing `--out`.

```sh
pdf2 export-form-data form.pdf --out values.json
# edit values in values.json
pdf2 import-form-data form.pdf values.json --out filled.pdf
pdf2 export-form-data form.pdf --format fdf --out values.fdf
pdf2 import-form-data form.pdf values.fdf --format fdf --out filled.pdf
```

### Authoring commands

The grouped authoring commands follow the same incremental-write rules as the
other editing commands. `set-choice` selects one or more options (export or
display values); more than one needs `/Ff` MultiSelect, and `--clear` writes an
empty selection. `--need-appearances` skips appearance regeneration and sets
`/AcroForm /NeedAppearances true`, while `--no-appearances` requires a
regenerated appearance and refuses a field that cannot rebuild one; without
either flag the library regenerates when possible and asks the viewer
otherwise. `regenerate-form-appearances` rebuilds every text and choice
widget appearance from its current value.

The PDF 2.0 metadata commands read UTF-8 JSON files whose shapes mirror the
corresponding `--json` read commands. Unknown fields, duplicate fields, wrong
types and values the library refuses are input errors (exit 2) and leave
`--out` untouched.

- `--measure <json-file>` is one object:
  `{"subtype":"RL","scaleRatio":"1 in = 1 ft"}` (`scaleRatio` may be `null` or
  omitted).
- `--geospatial <json-file>` is one object with required `gcs` and optional
  `bounds`, `dcs` (`null` or a coordinate-system object), `pdu`, `gpts`,
  `lpts` and `pcsm` (12 numbers or `null`). A coordinate-system object carries
  optional `type`, `epsg` and `wkt`:
  `{"type":"GEOGCS","epsg":4326,"wkt":"WGS 84"}`.
- `set-annotation-details` accepts `measure` (a measurement object or `null`),
  `geospatial` (a geospatial object or `null`), `redact` (a Redact details object
  or `null`) beside `rectDifferences` and `freeText` for the selected one-based
  annotation. A `redact` object carries `overlayText`, `defaultAppearance`,
  `quadding` (`0..=2`), `fillColor` (three `0..=1` components) and `repeat`. `measure: null`
  removes either `/Measure` kind; `geospatial: null` removes only a `/GEO`
  measure; `measure` and `geospatial` cannot both appear in one spec. The
  page's own `/Measure` and unrelated annotation keys are preserved, and a
  non-annotation target or wrong kind is refused with exit 2.
- `--requirements <json-file>` is an array (an empty array clears) of objects
  with required `subtype` and optional `requirementType`, `version` and `info`:
  `[{"requirementType":"Requirement","subtype":"PDFA","version":"1","info":"Archive"}]`.
- `set-piece-info` embeds `--data-file` as a fresh `/EmbeddedFile` stream in
  the entry's `/Private` key and accepts `--last-modified <date>` as a PDF
  date string (`PdfDate::parse`). `clear-piece-info` with `--application`
  removes only that entry and otherwise clears the page `/PieceInfo`.
- `--preferences <json-file>` for `set-viewer-preferences` is one object with
  the same keys `pdf2 viewer --json` prints: boolean `hideToolbar`,
  `hideMenubar`, `hideWindowUI`, `fitWindow`, `centerWindow`,
  `displayDocTitle`, `directionRightToLeft`, `printScalingNone` and
  `pickTrayByPdfSize`, plus optional string-or-null `nonFullScreenPageMode`,
  `duplex`, `viewArea`, `viewClip`, `printArea` and `printClip` (`MediaBox`,
  `CropBox`, `BleedBox`, `TrimBox` or `ArtBox`). Omitted flags are false;
  `clear-viewer-preferences` removes the dictionary. `clear-page-labels`
  removes `/PageLabels`, and `set-page-mode` / `set-page-layout` accept all
  PDF 2.0 names or `none` to clear the catalog entry.

The page content commands select one 1-based page with `--page <n>`.
`--content-file <path>` names a file whose raw bytes become the new content
stream: the bytes are read verbatim (not required to be UTF-8 and not parsed as
a CLI string) and written as an uncompressed stream. `replace-page-content`
makes that stream the page's only `/Contents`; `append-page-content` and
`prepend-page-content` add it after or before the existing streams (the
4096-stream page cap still applies); `clear-page-content` removes `/Contents`
without a content file. All four preserve the page dictionary, boxes and
`/Resources`. A missing file, a non-numeric or zero `--page`, an unknown
option or a missing `--content-file` is a usage error (exit 1); an unreadable
content or input file, or a page past the end, is an input error (exit 2).
`--out` is written only after the edit succeeds, so a refusal leaves it
untouched.

### Optional-content group `/Usage`

`pdf2 layers <file>` lists every group in `/OCProperties /OCGs` with its name,
intent, default visibility under `/D` and its `/Usage` dictionary (8.11.4.4).
`--json` reports `{"file":...,"layers":[{"id":"5 0","objectNumber":5,"name":...,
"intent":[...],"visibleByDefault":true,"usage":{...}}]}` where `usage` is
`null` when the group carries no `/Usage`, otherwise:

```json
{
  "viewState": "OFF",
  "printState": "ON",
  "exportState": "OFF",
  "creatorInfo": {"creator": "Author App", "producer": "PDF Maker", "creationDate": "D:20261229120000Z"},
  "language": "en-US",
  "pageElement": "Figure 1"
}
```

Omitted states default to `ON`; `creatorInfo`, `language` and `pageElement`
may be `null` or omitted. `set-optional-content-group-usage` takes `--id` as
`"<number> <generation>"` (or an object number) and either `--usage
<json-file>` holding that object (or JSON `null`) or `--clear`. It writes the
`/Usage` dictionary on a group declared in `/OCGs`, preserving every other key
of the group dictionary; an undeclared group, unknown state, missing
`creatorInfo.creator`, non-string value or text past 4096 bytes is refused
with exit 2 and leaves `--out` untouched. Screen rendering and
`visibleByDefault` only consult `/View /ViewState`: `Print` and `Export`
states do not hide a group from viewing.

### Optional-content configuration layout (`edit-document-organization`)

`edit-document-organization --spec <json-file>` accepts `documentParts`,
`threads`, `optionalContentGroups` and `optionalContentConfigurations`; `null`
clears the matching entry. Each object in
`optionalContentConfigurations.configurations` carries `name`, `baseState`,
`on` and `off`, and may also carry the Table 100 layout entries:

```json
{
  "optionalContentConfigurations": {
    "configurations": [{
      "name": "Light",
      "baseState": "ON",
      "on": ["4 0"],
      "off": ["5 0"],
      "order": ["4 0", ["5 0"]],
      "rbgroups": [["4 0", "5 0"]],
      "locked": ["5 0"],
      "listMode": "VisiblePages"
    }],
    "selected": "Light"
  }
}
```

`order` is an array of `"number generation"` group ids or nested arrays (up to
64 levels), `rbgroups` is an array of id arrays, `locked` is an id array and
`listMode` is `AllPages` (the default when omitted) or `VisiblePages`. The
written layout entries preserve the configuration's other fields and the `/D`
default configuration. Undeclared group ids, duplicate `/Order` or `/Locked`
ids, ids repeated or overlapping in `/RBGroups`, unknown list modes and more
than 4096 layout entries are refused with exit code 2 and no output.
`set-optional-content-default` accepts the same optional layout keys inside its
`--configuration` JSON object (with layer names or ids for `on`, `off` and
layout entries); when all layout keys are omitted an existing `/D` layout is
preserved.

The page thumbnail commands select one 1-based page with `--page <n>`.
`page-thumbnail` reports the `/Thumb` image's width, height, bits per
component, colour space, filters and payload size; `--json` adds
`hasPageThumbnail`, and `--out <path>` writes the payload with non-image
filters decoded and the terminal image codec (for example `/DCTDecode` left as
the JPEG) in place. `set-page-thumbnail` reads `<rgb-file>` as raw 8-bit RGB
samples (`width × height × 3` bytes; `--rgb-file <path>` is an alias) and
writes a Flate-compressed `/DeviceRGB` 8-bit `/Thumb` stream; `--width` and
`--height` are positive integers up to 65535. `clear-page-thumbnail` removes
`/Thumb`. Invalid dimensions or a mismatched length are input errors (exit 2)
and leave `--out` untouched; a missing thumbnail is an input error with
`--out` and prints `none` otherwise.

`pdf2 --help` prints the full usage, `pdf2 --version` the CLI version.

## Options

- `--password <pw>` (`-p`) — password for an AES-256 encrypted document.
  Wrong or missing passwords are reported, never guessed.
-- `--json` — machine-readable output for the reading commands and the editing
  commands that report a result (`set-metadata-fields`, `set-outlines`,
  `add-link`, `add-annotation`, `remove-annotation`, `clear-annotations`,
  `flatten-annotations`, and the grouped authoring commands).
- `--page <n>` (`-n`) — page for page-selecting commands, counting from 1.
- `--all` (`-a`) — every page for page-selecting commands.

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | success |
| 1 | the command line is wrong (unknown command, unknown option, no file) |
| 2 | the file could not be read, decrypted, parsed or interpreted |

Error messages go to stderr and start with `error: `; the command never panics
on a malformed file.

## JSON shapes

```json
{"file":"a.pdf","version":"2.0","pages":3,"encrypted":false,"permissions":null,"encryption":null,"metadata":true}
{"file":"secret.pdf","version":"2.0","pages":1,"encrypted":true,"permissions":-1,"encryption":{"version":5,"revision":6,"keyLength":256,"encryptMetadata":true,"stringCipher":"AES-256","streamCipher":"AES-256","embeddedCipher":"AES-256","cryptFilters":{"StdCF":"AES-256"}},"metadata":true}
{"file":"a.pdf","pages":[{"index":1,"object":"5 0","mediaBox":[0,0,200,300],"cropBox":[0,0,200,300],"rotate":90,"contents":["4 0"]}]}
{"file":"a.pdf","pages":[{"index":1,"text":"Hello"}]}
{"file":"a.pdf","pages":[{"page":1,"images":[{"name":"Im1","object":"5 0","inline":false,"width":8,"height":8,"bitsPerComponent":8,"colorSpace":"DeviceRGB","filters":["FlateDecode"],"mask":null,"predictor":null,"interpolate":false}]}]}
{"file":"a.pdf","page":1,"index":0,"name":"Im1","inline":false,"bytes":1234,"encoded":true,"codec":"DCTDecode","out":"image.jpg"}
{"file":"a.pdf","pages":[{"page":1,"fonts":[{"name":"F1","object":"5 0","subtype":"TrueType","baseFont":"CrimsonText-Regular","encoding":"WinAnsiEncoding","embedded":"TrueType","toUnicode":false,"widths":224,"defaultWidth":500,"firstChar":32,"lastChar":255,"descendants":[]}]}]}
{"file":"a.pdf","page":1,"name":"F1","bytes":27888,"out":"font.ttf"}
{"file":"a.pdf","page":1,"hasPageThumbnail":true,"width":8,"height":8,"bitsPerComponent":8,"colorSpace":"DeviceRGB","filters":["FlateDecode"],"bytes":192}
{"file":"a.pdf","pages":3,"ok":true,"failures":[]}
{"file":"a.pdf","out":"b.pdf","bookmarks":5}
{"file":"a.pdf","out":"b.pdf","page":5,"flattened":2}
```

`encryption` is `null` for an unencrypted document; for an encrypted one it
names the handler `/V` and `/R`, the key length in bits, `/EncryptMetadata`,
the string, stream and embedded-file ciphers (`Identity`, `RC4`, `AES-128` or
`AES-256`) and each `/CF` crypt filter by name, with no key material. The
human-readable `info` output is unchanged.

`links` and `open-action` report `action` (`uri`, `goto`, `gotor`, `launch`,
`thread`, `hide`, `named` or `other`) and `target`; structured fields follow
the action: `page` (1-based) and `kind` for destinations, `file`/`name`/
`newWindow` for `gotor`, `file` for `launch`, `file`/`thread` for `thread`,
`fields`/`hidden` for `hide`, and `name` for `named`. Human output spells the
same values (`gotor remote.pdf page 3 (fitHorizontally) new-window`,
`launch app.exe`, `thread article.pdf thread-7`, `show Field.A,Field.B`,
`named NextPage`).

`images` lists each page's `/Resources /XObject` entries whose `/Subtype` is
`/Image` (including indirect `/Resources`, `/XObject` dictionaries and entries),
followed by inline images scanned from the page content streams. `mask` is
`null` or a `+`-joined summary of `imageMask`, `softMask`, `stencilMask` and
`colorKey`; `predictor` is the stated `/DecodeParms` value, or `null`.
`inline: true` entries have `name` and `object` as `null`; filter abbreviations
are expanded to their full names.

`images --extract <index> --out <path>` writes the selected image (zero-based
index in `page_images` order, on page 1 unless `--page` names another) to
`--out`. Generic filters and predictors are decoded; a terminal `/DCTDecode`,
`/JPXDecode`, `/JBIG2Decode` or `/CCITTFaxDecode` is unwrapped from any earlier
generic filters and written still encoded, with `encoded: true` and its `codec`
in JSON (`codec: null` and `encoded: false` for decoded samples). An
out-of-range index, a decode failure or an over-cap decode exits 2 without
writing `--out`; `--extract` needs `--out` and one page (not `--all`).

`fonts` lists each page's effective `/Resources /Font` entries (`object` is
`null` for a font dictionary written directly in the resource dictionary).
`encoding` summarizes a name, embedded CMap or dictionary encoding with its
`/Differences` count; `embedded` names the program type (`Type1`, `TrueType`,
a `/FontFile3` subtype such as `Type1C`, `CIDFontType0C` or `OpenType`, or
`Type3`). `widths` counts the explicit `/Widths` entries or the glyph widths
described by `/W`; `defaultWidth` is `/MissingWidth` or `/DW`. Composite
(`Type0`) fonts also list each `/DescendantFonts` entry with its subtype, base
font, embedded program, width count and default width, and their first
descendant's widths/default width are repeated on the parent. Missing pages are
input errors (exit 2) and malformed or cyclic indirect resource references are
refused rather than followed indefinitely. Both commands use the core
`Document::page_images`, `Document::page_image_data` and `Document::page_fonts`
readers, which the wasm binding also exposes as `pageImages`, `pageImageData`,
`pageFonts` and `pageInventory`.

`fonts --extract <name>` decodes one resource's embedded `/FontFile`,
`/FontFile2` or `/FontFile3` program through `Document::page_font_program`
(following `/FontDescriptor` entries and composite `/DescendantFonts`); raw
program bytes go to `--out <path>` or stdout, and `--json` reports
`{page, name, bytes, out}` when `--out` is given or `{page, name, bytes, data}`
on stdout. An unknown resource or a font without an embedded program is an
input error (exit 2); decode failures and the document decoded limit are
refused, not truncated.

A page dictionary written directly in its parent's `/Kids` array has no object
id, so `object` is `null` in JSON and `-` in the human output.

## Examples

```sh
pdf2 info report.pdf
pdf2 pages report.pdf | head -20
pdf2 images report.pdf --page 1 --json
pdf2 images report.pdf --page 1 --extract 0 --out image.bin --json
pdf2 fonts report.pdf --all --json
pdf2 fonts report.pdf --page 1 --extract F1 --out font.ttf
pdf2 text report.pdf --all > report.txt
pdf2 check report.pdf || echo "the file has unreadable pages"
pdf2 info secret.pdf --password user --json
```

## Licence

Dual-licensed under `MIT` or the [UNLICENSE](http://unlicense.org/), like the
`pdf2` crate.
