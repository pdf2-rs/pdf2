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
| `pdf2 info <file>` | document version, page count, encryption and metadata state |
| `pdf2 pages <file>` | every page: object id, media box, crop box, rotation, content stream ids |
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
| `pdf2 set-button <file> <field> <state> --out <path>` | choose a button appearance state |
| `pdf2 set-default <file> <field> <value> --out <path>` | set a field's default `/DV` value |
| `pdf2 set-field-flag <file> <field> --flag <name> [--off] --out <path>` | set or clear one `/Ff` flag |
| `pdf2 attach <file> <name> <payload> --out <path> [--description <text>]` | embed a file in `/EmbeddedFiles` |
| `pdf2 set-outlines <file> --outlines <json-file> --out <path> [--json]` | replace the bookmark tree |
| `pdf2 set-box <file> --page <n> --box <name> --rect <x0> <y0> <x1> <y1> --out <path>` | set one page box |
| `pdf2 rotate <file> --page <n> --degrees <d> --out <path>` | set one page's `/Rotate` |
| `pdf2 set-page-labels <file> --start <n> ... --out <path>` | write one `/PageLabels` range |
| `pdf2 set-metadata <file> <xmp-file> --out <path>` | replace the catalog XMP packet |
| `pdf2 set-metadata-fields <file> --title ... --out <path> [--json]` | update structured XMP fields |
| `pdf2 set-info <file> --title ... --out <path>` | update trailer `/Info` fields |
 | `pdf2 add-page <file> [--content <stream>] --out <path>` | append a page |
 | `pdf2 remove-page <file> --page <n> --out <path>` | delete a page |
 | `pdf2 add-link <file> --page <n> --rect <x0> <y0> <x1> <y1> (--uri <uri> \| --dest-page <n> [--fit \| --xyz <left> <top> <zoom>]) --out <path>` | add a URI or GoTo link annotation |
 | `pdf2 add-annotation <file> --page <n> --kind <kind> --rect <x0> <y0> <x1> <y1> [--contents <text>] [--color <r> <g> <b>] [--title <text>] [--subject <text>] [--opacity <f>] --out <path>` | add a markup, text, shape or line annotation |
 | `pdf2 remove-annotation <file> --page <n> --index <n> --out <path>` | remove one annotation by its one-based index |
 | `pdf2 clear-annotations <file> (--page <n> \| --all) --out <path>` | remove every annotation from one page or all pages |

#### Annotation commands

All page numbers count from 1. `remove-annotation --index <n>` also counts
from 1: it selects the nth annotation in the page's `/Annots` order, the same
order `pdf2 annotations` prints for that page.

- `add-link` takes `--rect x0 y0 x1 y1` and either `--uri <uri>` or
  `--dest-page <n>`. A destination page uses `/Fit` by default (also accepted
  explicitly as `--fit`), or `/XYZ` when `--xyz <left> <top> <zoom>` is given;
  each XYZ value is a number or `null` to leave that coordinate unchanged.
  `--fit` and `--xyz` require `--dest-page` and cannot be combined.
- `add-annotation` takes `--kind` one of `highlight`, `underline`,
  `strikeout`, `text`, `freetext`, `square`, `circle` or `line`, and
  `--rect x0 y0 x1 y1`. For every kind except `line` the rectangle must have
  positive width and height after normalising (inverted corners are accepted);
  for `line`, `(x0, y0)` and `(x1, y1)` are the endpoints and must differ.
  `--contents`, `--title` and `--subject` set the matching annotation strings;
  `--color r g b` sets three `0..=1` components and `--opacity f` sets `/CA`
  in `0..=1`. Defaults: yellow for `highlight` and `text`, red for `underline`
  and `strikeout`, black for the others; free text is drawn at 12 pt and shapes
  and lines use a 1 pt stroke.
- `remove-annotation` removes one entry from a page's `/Annots`; a page or
  index that does not exist is an input error (exit 2).
- `clear-annotations` takes either `--page <n>` or `--all` and removes the
  `/Annots` entry of the selected page(s).

Invalid rectangles, colours, opacity values, kinds, page numbers and unknown
options are refused with exit 1 before the input is written; an unreadable or
wrongly decrypted input, or a page/index past the end, exits 2. `--out` is
only written after the update is built, so a refusal leaves it untouched.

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
- `open`, `bold` and `italic` (booleans, default `false`) map to the bookmark's
  `/F` flags; `children` (array, default `[]`) nests the same object shape.

Example:

```sh
pdf2 set-outlines book.pdf --outlines bookmarks.json --out book-edited.pdf
```

`pdf2 --help` prints the full usage, `pdf2 --version` the CLI version.

## Options

- `--password <pw>` (`-p`) — password for an AES-256 encrypted document.
  Wrong or missing passwords are reported, never guessed.
-- `--json` — machine-readable output for the reading commands and the editing
  commands that report a result (`set-metadata-fields`, `set-outlines`,
  `add-link`, `add-annotation`, `remove-annotation`, `clear-annotations`).
- `--page <n>` (`-n`) — page for `text`, counting from 1.
- `--all` (`-a`) — every page for `text`.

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
{"file":"a.pdf","version":"2.0","pages":3,"encrypted":false,"metadata":true}
{"file":"a.pdf","pages":[{"index":1,"object":"5 0","mediaBox":[0,0,200,300],"cropBox":[0,0,200,300],"rotate":90,"contents":["4 0"]}]}
{"file":"a.pdf","pages":[{"index":1,"text":"Hello"}]}
{"file":"a.pdf","pages":3,"ok":true,"failures":[]}
{"file":"a.pdf","out":"b.pdf","bookmarks":5}
```

A page dictionary written directly in its parent's `/Kids` array has no object
id, so `object` is `null` in JSON and `-` in the human output.

## Examples

```sh
pdf2 info report.pdf
pdf2 pages report.pdf | head -20
pdf2 text report.pdf --all > report.txt
pdf2 check report.pdf || echo "the file has unreadable pages"
pdf2 info secret.pdf --password user --json
```

## Licence

Dual-licensed under `MIT` or the [UNLICENSE](http://unlicense.org/), like the
`pdf2` crate.
