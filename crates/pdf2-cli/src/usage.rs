//! The command-line usage text shown by `--help` and usage errors.

pub(crate) const USAGE: &str = "\
pdf2 — inspect PDF 2.0 files

Usage:
  pdf2 info <file> [--password <pw>] [--json]
  pdf2 permissions <file> [--password <pw>] [--json]
  pdf2 pages <file> [--password <pw>] [--json]
  pdf2 remove-page <file> --page <n> --out <path> [--password <pw>]
  pdf2 declared-pages <file> [--password <pw>] [--json]
  pdf2 annotations <file> [--password <pw>] [--json]
  pdf2 watermark-annotations <file> --page <n> [--password <pw>] [--json]
  pdf2 annotations <file> [--page <n>] --extract-appearance <n> [--role normal|rollover|down] [--out <path>] [--password <pw>] [--json]
  pdf2 add-link <file> --page <n> --rect <x0> <y0> <x1> <y1> (--uri <uri> | --dest-page <n> [--fit | --xyz <left> <top> <zoom>] | --named-dest <name>) --out <path> [--password <pw>] [--json]
  pdf2 add-annotation <file> --page <n> --kind <highlight|underline|strikeout|squiggly|text|freetext|square|circle|line|caret|redact|popup|watermark> --rect <x0> <y0> <x1> <y1> [--contents <text>] [--icon <Comment|Key|Note|Help|NewParagraph|Paragraph|Insert>] [--open] [--parent <n>] [--color <r> <g> <b>] [--title <text>] [--subject <text>] [--opacity <f>] [--unique-name <text>] [--modified <date>] [--created <date>] [--blend-mode <name>] [--interior-color <r> <g> <b>] [--border-style <S|D|B|I|U>] [--border-width <f>] --out <path> [--password <pw>] [--json]
  pdf2 add-file-attachment <file> --page <n> --rect <x0> <y0> <x1> <y1> --name <name> --data <path> [--description <text>] [--color <r> <g> <b>] --out <path> [--password <pw>] [--json]
  pdf2 attachment-annotations <file> --page <n> [--password <pw>] [--json]
  pdf2 add-stamp <file> --page <n> --rect <x0> <y0> <x1> <y1> --name <stamp> [--contents <text>] [--color <r> <g> <b>] --out <path> [--password <pw>] [--json]
  pdf2 rename-form-field <file> <field> <new-name> --out <path> [--password <pw>] [--json]
  pdf2 set-named-destination <file> --name <name> --page <n> [--fit | --fit-h <top> | --fit-v <left> | --xyz <left> <top> <zoom>] --out <path> [--password <pw>] [--json]
  pdf2 remove-named-destination <file> <name> --out <path> [--password <pw>] [--json]
  pdf2 insert-page <file> --page <n> [--content <stream>] --out <path> [--password <pw>] [--json]
  pdf2 duplicate-page <file> --page <n> --out <path> [--password <pw>] [--json]
  pdf2 move-page <file> --from <n> --to <n> --out <path> [--password <pw>] [--json]
  pdf2 add-path-annotation <file> --page <n> --kind <ink|polygon|polyline> --points <x,y ...>[; <x,y ...>] [--color <r> <g> <b>] [--interior-color <r> <g> <b>] [--width <f>] --out <path> [--password <pw>] [--json]
  pdf2 import-page <target-file> --from <source-file> --page <n> [--at <n>] --out <path> [--password <pw>] [--source-password <pw>] [--json]
  pdf2 import-pages <target-file> --from <source-file> --pages <list> --out <path> [--password <pw>] [--source-password <pw>] [--json]
  pdf2 import-document <target-file> --from <source-file> --out <path> [--password <pw>] [--source-password <pw>] [--json]
  pdf2 merge <out> --from <file> [--from <file>...] [--password <pw>] [--json]
  pdf2 extract-pages <file> --pages <list> --out <path> [--password <pw>] [--json]
  pdf2 set-catalog-version <file> <version> --out <path> [--password <pw>] [--json]
  pdf2 clear-catalog-version <file> --out <path> [--password <pw>] [--json]
  pdf2 remove-annotation <file> --page <n> --index <n> --out <path> [--password <pw>] [--json]
  pdf2 clear-annotations <file> (--page <n> | --all) --out <path> [--password <pw>] [--json]
  pdf2 flatten-annotations <file> (--page <n> | --all) --out <path> [--password <pw>] [--json]
  pdf2 forms <file> [--settings] [--password <pw>] [--json]
  pdf2 field-choices <file> <name> [--password <pw>] [--json]
  pdf2 form-field <file> <name> [--password <pw>] [--json]
  pdf2 fill <file> <field> <value> --out <path> [--need-appearances] [--password <pw>]
  pdf2 export-form-data <file> [--format json|fdf] [--out <data-file>] [--password <pw>] [--json]
  pdf2 import-form-data <file> <data-file> [--format json|fdf] --out <path> [--need-appearances | --no-appearances] [--password <pw>] [--json]
  pdf2 set-choice <file> <field> (--clear | <value>...) [--need-appearances | --no-appearances] --out <path> [--password <pw>] [--json]
  pdf2 regenerate-form-appearances <file> --out <path> [--password <pw>] [--json]
  pdf2 links <file> [--password <pw>] [--json]
  pdf2 set-button <file> <field> <state> --out <path> [--password <pw>]
  pdf2 outlines <file> [--password <pw>] [--json]
  pdf2 set-outlines <file> --outlines <json-file> --out <path> [--password <pw>] [--json]
  pdf2 set-named-destinations <file> --destinations <json-file> --out <path> [--password <pw>] [--json]
  pdf2 clear-named-destinations <file> --out <path> [--password <pw>] [--json]
  pdf2 set-default <file> <field> <value> --out <path> [--password <pw>]
  pdf2 structure <file> [--password <pw>] [--json]
  pdf2 set-field-flag <file> <field> --flag <read-only|required|no-export|multiline|comb|file-select|do-not-spell-check|do-not-scroll> [--off] --out <path> [--password <pw>]
  pdf2 destinations <file> [--password <pw>] [--json]
  pdf2 fragment <file> <uri> [--password <pw>] [--json]
  pdf2 open-action <file> [--password <pw>] [--json]
  pdf2 parts <file> [--password <pw>] [--json]
  pdf2 layers <file> [--password <pw>] [--json]
  pdf2 stream-data <file> <object> [--password <pw>] [--json]
  pdf2 pieces <file> [--page <n> | --all] [--password <pw>] [--json]
  pdf2 page-units <file> [--password <pw>] [--json]
  pdf2 page-boxes <file> [--page <n> | --all] [--password <pw>] [--json]
  pdf2 add-page <file> [--content <stream>] --out <path> [--password <pw>]
  pdf2 add-text-page <file> (--text <string>... | --lines <json-file>) [--size <points>] [--width <points>] [--height <points>] --out <path> [--password <pw>]
  pdf2 add-image-page <file> --image <path> --format <rgb|gray|jpeg> --width <n> --height <n> [--rect x,y,w,h] --out <path> [--password <pw>]
  pdf2 associated-files <file> [--password <pw>] [--json]
  pdf2 associated-file-data <file> [--index <n>] --out <path> [--password <pw>] [--json]
  pdf2 intents <file> [--password <pw>] [--json]
  pdf2 output-profile <file> [--index <n>] --out <path> [--password <pw>] [--json]
  pdf2 set-metadata <file> <xmp-file> --out <path> [--password <pw>]
  pdf2 set-metadata-fields <file> [--title <s>] [--creator <s>] [--description <s>] [--producer <s>] [--create-date <d>] [--modify-date <d>] --out <path> [--password <pw>] [--json]
  pdf2 viewer <file> [--password <pw>] [--json]
  pdf2 set-info <file> [--title <s>] [--author <s>] [--subject <s>] [--keywords <s>] [--creator <s>] [--producer <s>] [--creation-date <d>] [--mod-date <d>] [--trapped <True|False|Unknown>] [--info-entry <name>=<value>] [--remove-info-entry <name>] --out <path> [--password <pw>]
  pdf2 linearization <file> [--password <pw>] [--json]
  pdf2 set-page-labels <file> (--start <n> [--style <D|R|r|A|a>] [--prefix <text>] [--first <n>] | --ranges <json-file>) --out <path> [--password <pw>] [--json]
  pdf2 requirements <file> [--password <pw>] [--json]
  pdf2 set-requirements <file> --requirements <json-file> --out <path> [--password <pw>] [--json]
  pdf2 clear-requirements <file> --out <path> [--password <pw>] [--json]
  pdf2 set-measurement <file> --page <n> --measure <json-file> --out <path> [--password <pw>] [--json]
  pdf2 clear-measurement <file> --page <n> --out <path> [--password <pw>] [--json]
  pdf2 set-geospatial <file> --page <n> --geospatial <json-file> --out <path> [--password <pw>] [--json]
  pdf2 clear-geospatial <file> --page <n> --out <path> [--password <pw>] [--json]
  pdf2 set-piece-info <file> --page <n> --application <name> --data-file <path> [--last-modified <date>] --out <path> [--password <pw>] [--json]
  pdf2 clear-piece-info <file> --page <n> [--application <name>] --out <path> [--password <pw>] [--json]
  pdf2 mark-info <file> [--password <pw>] [--json]
  pdf2 set-mark-info <file> [--marked <true|false>] [--suspects <true|false>] [--user-properties <true|false>] --out <path> [--password <pw>] [--json]
  pdf2 clear-mark-info <file> --out <path> [--password <pw>] [--json]
  pdf2 page-label-ranges <file> [--password <pw>] [--json]
  pdf2 page-metadata <file> --page <n> [--fields] [--out <path>] [--password <pw>] [--json]
  pdf2 set-page-metadata <file> --page <n> <xmp-file> --out <path> [--password <pw>] [--json]
  pdf2 clear-page-metadata <file> --page <n> --out <path> [--password <pw>] [--json]
  pdf2 page-thumbnail <file> --page <n> [--out <path>] [--password <pw>] [--json]
  pdf2 set-page-thumbnail <file> --page <n> --width <n> --height <n> <rgb-file> --out <path> [--password <pw>] [--json]
  pdf2 clear-page-thumbnail <file> --page <n> --out <path> [--password <pw>] [--json]
  pdf2 additional-actions <file> [--page <n>] [--password <pw>] [--json]
  pdf2 collection <file> [--password <pw>] [--json]
  pdf2 page-group <file> --page <n> [--password <pw>] [--json]
  pdf2 set-page-group <file> --page <n> [--color-space <name>] [--isolated] [--knockout] --out <path> [--password <pw>] [--json]
  pdf2 clear-page-group <file> --page <n> --out <path> [--password <pw>] [--json]
  pdf2 page-viewports <file> --page <n> [--password <pw>] [--json]
  pdf2 set-page-viewports <file> --page <n> --viewports <json-file> --out <path> [--password <pw>] [--json]
  pdf2 clear-page-viewports <file> --page <n> --out <path> [--password <pw>] [--json]
  pdf2 set-transition-effect <file> --page <n> [--dimension H|V] [--motion I|O] [--direction <degrees>] --out <path> [--password <pw>] [--json]
  pdf2 set-field-metadata <file> <field> [--tooltip <text>] [--mapping-name <text>] [--rich-text <text>] [--default-style <text>] [--clear-tooltip|--clear-mapping-name|--clear-rich-text|--clear-default-style] --out <path> [--password <pw>] [--json]
  pdf2 set-viewer-preferences <file> --preferences <json-file> --out <path> [--password <pw>] [--json]
  pdf2 set-additional-actions <file> [--page <n>] --actions <json-file> --out <path> [--password <pw>] [--json]
  pdf2 clear-additional-actions <file> [--page <n>] --out <path> [--password <pw>] [--json]
  pdf2 set-collection <file> --collection <json-file> --out <path> [--password <pw>] [--json]
  pdf2 clear-collection <file> --out <path> [--password <pw>] [--json]
  pdf2 set-annotation-reply <file> --page <n> --annotation <n> --target <n> [--type reply|group] --out <path> [--password <pw>] [--json]
  pdf2 clear-annotation-reply <file> --page <n> --annotation <n> --out <path> [--password <pw>] [--json]
  pdf2 set-field-options <file> <field> --options <json-file> --out <path> [--password <pw>] [--json]
  pdf2 clear-field-options <file> <field> --out <path> [--password <pw>] [--json]
  pdf2 set-field-actions <file> <field> --actions <json-file> --out <path> [--password <pw>] [--json]
  pdf2 clear-field-actions <file> <field> --out <path> [--password <pw>] [--json]
  pdf2 set-form-calculation-order <file> --fields <json-file> --out <path> [--password <pw>] [--json]
  pdf2 clear-form-calculation-order <file> --out <path> [--password <pw>] [--json]
  pdf2 set-field-appearance <file> <field> --widget <n> --appearance <json-file> --out <path> [--password <pw>] [--json]
  pdf2 clear-field-appearance <file> <field> --widget <n> --out <path> [--password <pw>] [--json]
  pdf2 set-optional-content-default <file> --configuration <json-file> --out <path> [--password <pw>] [--json]
  pdf2 set-optional-content-group-usage <file> --id <id> (--usage <json-file> | --clear) --out <path> [--password <pw>] [--json]
  pdf2 add-text-field <file> --page <n> --spec <json-file> --out <path> [--password <pw>] [--json]
  pdf2 add-checkbox-field <file> --page <n> --spec <json-file> --out <path> [--password <pw>] [--json]
  pdf2 add-choice-field <file> --page <n> --spec <json-file> --out <path> [--password <pw>] [--json]
  pdf2 add-radio-group <file> --page <n> --spec <json-file> --out <path> [--password <pw>] [--json]
  pdf2 add-signature-field <file> --page <n> --spec <json-file> --out <path> [--password <pw>] [--json]
  pdf2 set-attachment-params <file> --name <name> --spec <json-file> --out <path> [--password <pw>] [--json]
  pdf2 remove-form-field <file> <field> --out <path> [--password <pw>] [--json]
  pdf2 set-annotation-properties <file> --page <n> --annotation <n> --spec <json-file> --out <path> [--password <pw>] [--json]
  pdf2 edit-document-organization <file> --spec <json-file> --out <path> [--password <pw>] [--json]
  pdf2 clear-viewer-preferences <file> --out <path> [--password <pw>] [--json]
  pdf2 clear-page-labels <file> --out <path> [--password <pw>] [--json]
  pdf2 set-page-mode <file> --mode <UseNone|UseOutlines|UseThumbs|FullScreen|UseOC|UseAttachments|none> --out <path> [--password <pw>] [--json]
  pdf2 set-page-layout <file> --layout <SinglePage|OneColumn|TwoColumnLeft|TwoColumnRight|TwoPageLeft|TwoPageRight|none> --out <path> [--password <pw>] [--json]
  pdf2 set-language <file> --language <tag> --out <path> [--password <pw>] [--json]
  pdf2 clear-language <file> --out <path> [--password <pw>] [--json]
  pdf2 set-marked <file> [--off] --out <path> [--password <pw>] [--json]
  pdf2 set-open-action <file> (--uri <uri> | --page <n> | --dest <name>) --out <path> [--password <pw>] [--json]
  pdf2 clear-open-action <file> --out <path> [--password <pw>] [--json]
  pdf2 xmp <file> [--out <path>] [--password <pw>]
  pdf2 metadata-fields <file> [--password <pw>] [--json]
  pdf2 extensions <file> [--password <pw>] [--json]
  pdf2 attachments <file> [--extract <name> [--out <path>] | --verify <name>] [--password <pw>] [--json]
  pdf2 attach <file> <name> <payload> [--description <text>] [--relationship <name>] [--document | --page <n> --annotation <m>] --out <path> [--password <pw>]
  pdf2 update-attachment <file> <name> <payload> [--description <text>] [--relationship <name>] --out <path> [--password <pw>] [--json]
  pdf2 remove-attachment <file> <name> --out <path> [--password <pw>] [--json]
  pdf2 remove-page-attachment <file> --page <n> --name <name> --out <path> [--password <pw>] [--json]
  pdf2 remove-annotation-attachment <file> --page <n> --annotation <m> --name <name> --out <path> [--password <pw>] [--json]
  pdf2 reset-form-field <file> <field> --out <path> [--password <pw>] [--json]
  pdf2 reset-form <file> --out <path> [--password <pw>] [--json]
  pdf2 document-pieces <file> [--password <pw>] [--json]
  pdf2 set-document-piece <file> <application> [--last-modified <date>] [--private <text>] --out <path> [--password <pw>] [--json]
  pdf2 clear-document-piece <file> <application> --out <path> [--password <pw>] [--json]
  pdf2 rename-attachment <file> <name> <new-name> --out <path> [--password <pw>] [--json]
  pdf2 add-push-button-field <file> --page <n> --spec <json-file> --out <path> [--password <pw>] [--json]
  pdf2 set-form-defaults <file> --spec <json-file> --out <path> [--password <pw>] [--json]
  pdf2 set-annotation-details <file> --page <n> --index <m> --spec <json-file> --out <path> [--password <pw>] [--json]
  pdf2 images <file> [--page <n> | --all] [--extract <index> --out <path>] [--password <pw>] [--json]
  pdf2 fonts <file> [--page <n> | --all] [--extract <name> [--out <path>]] [--password <pw>] [--json]
  pdf2 text <file> [--page <n> | --all] [--password <pw>] [--json]
  pdf2 spans <file> [--page <n> | --all] [--password <pw>] [--json]
  pdf2 glyphs <file> [--page <n> | --all] [--password <pw>] [--json]
  pdf2 search <file> <text> [--password <pw>] [--json]
  pdf2 measurements <file> [--page <n> | --all] [--password <pw>] [--json]
  pdf2 transparency <file> [--page <n> | --all] [--password <pw>] [--json]
  pdf2 page-labels <file> [--password <pw>] [--json]
  pdf2 page-content <file> [--page <n> | --all] [--password <pw>] [--json]
  pdf2 page-content-count <file> [--page <n> | --all] [--password <pw>] [--json]
  pdf2 replace-page-content <file> --page <n> --content-file <path> --out <path> [--password <pw>] [--json]
  pdf2 append-page-content <file> --page <n> --content-file <path> --out <path> [--password <pw>] [--json]
  pdf2 prepend-page-content <file> --page <n> --content-file <path> --out <path> [--password <pw>] [--json]
  pdf2 clear-page-content <file> --page <n> --out <path> [--password <pw>] [--json]
  pdf2 geospatial <file> [--page <n> | --all] [--password <pw>] [--json]
  pdf2 set-box <file> --page <n> --box <media|crop|trim|bleed|art> --rect <x0> <y0> <x1> <y1> --out <path> [--password <pw>]
  pdf2 document-id <file> [--password <pw>] [--json]
  pdf2 limits <file> [--password <pw>] [--json]
  pdf2 contains-object <file> <object> [--password <pw>] [--json]
  pdf2 xref-summary <file> [--password <pw>] [--json]
  pdf2 stream-offset <file> <object> [--password <pw>] [--json]
  pdf2 page-at <file> <x> <y> [--password <pw>] [--json]
  pdf2 page-rotation <file> [--page <n> | --all] [--password <pw>] [--json]
  pdf2 check <file> [--strict] [--profile pdf2|pdfa-1b|pdfa-2b|pdfa-3b|pdfa-4]... [--password <pw>] [--json]
  pdf2 render <file> [--page <n>] [--scale <f>] [--region <x0,y0,x1,y1>] --out <path> [--password <pw>] [--json]
  pdf2 rotate <file> --page <n> --degrees <d> --out <path> [--password <pw>]
  pdf2 --help
  pdf2 --version

Commands:
  permissions  decoded /P permission bits, or unencrypted
  info    document version, page count, encryption handler details and metadata state
  pages   every page: object id, media box, crop box, rotation, content ids, label
  remove-page  delete one page and write an incremental copy to --out
  declared-pages  declared /Pages /Count and actual page count
  annotations  every page annotation: subtype, rectangle, contents and flags (--extract-appearance extracts one normal, rollover or down appearance)
  watermark-annotations  list a page's Watermark annotations with FixedPrint details
  add-link  add a URI, GoTo or named-destination link annotation and write an incremental copy to --out
  add-annotation  add a markup, text, shape, line, popup or watermark annotation and write an incremental copy to --out
  add-file-attachment  embed a file and add a FileAttachment annotation
  attachment-annotations  list a page's FileAttachment annotations
  add-stamp  add a Stamp annotation with a generated label appearance
  rename-form-field  rename a field's own name segment and write an incremental copy
  set-named-destination  add or replace one named destination and write an incremental copy
  remove-named-destination  remove one named destination and write an incremental copy
  insert-page  insert a page at a position and write an incremental copy
  duplicate-page  duplicate a page and write an incremental copy
  move-page  move a page to another position and write an incremental copy
  add-path-annotation  add an Ink, Polygon or Polyline annotation and write an incremental copy to --out
  import-page  copy a page from another PDF into the document and write an incremental copy to --out
  import-pages  append selected pages from another PDF and write an incremental copy to --out
  import-document  append every page of another PDF and write an incremental copy to --out
  merge  assemble a new PDF from every page of one or more input files
  extract-pages  write a new PDF containing selected pages of one input file
  set-catalog-version  set the catalog /Version name and write an incremental copy to --out
  remove-annotation  remove one annotation by its one-based page index and write an incremental copy to --out
  clear-annotations  remove every annotation from one page or all pages and write an incremental copy to --out
  flatten-annotations  fold visible annotation appearances into page content and write an incremental copy to --out
  forms   AcroForm fields: name, kind, value and flags (--settings for /NeedAppearances and /SigFlags, --defaults for /DR default resources)
  field-choices  list /Opt options of a named choice field
  form-field  details of one named AcroForm field
  fill    set a text or choice field value and write an incremental copy to --out
  export-form-data  export AcroForm field names, kinds, values, defaults and choices as JSON or FDF
  import-form-data  import form field values from JSON or FDF atomically and write an incremental copy
  set-choice  select one or more choice options, or clear the value, and write an incremental copy
  regenerate-form-appearances  rebuild text and choice appearances and write an incremental copy
  links   every link annotation: rectangle, action target and contents
  set-button  choose a button state and write an incremental copy to --out
  outlines  the document bookmark tree
  set-outlines  replace the bookmark tree from a JSON file and write an incremental copy to --out
  set-named-destinations  replace catalog named destinations from a JSON array and write an incremental copy
  clear-named-destinations  remove catalog named destinations and write an incremental copy
  set-default  set a field's default /DV value and write an incremental copy to --out
  structure  tagged PDF structure tree and /MarkInfo /Marked state
  set-field-flag  set or clear one field /Ff flag and write an incremental copy to --out
  destinations  named destinations: name, page and destination kind
  fragment  resolve a URI fragment destination (#page= or nameddest=)
  open-action  the catalog /OpenAction destination or action
  parts   PDF 2.0 document part hierarchy: id, parent and children
  layers  optional-content groups with names, intents, visibility and /Usage dictionaries
  stream-data  decoded bytes of one object stream
  pieces  /PieceInfo application entries for selected pages
  page-units  each page's effective /UserUnit and media-box dimensions
  page-boxes  effective media, crop, trim, bleed and art boxes
  add-page  append a page (with optional content stream) and write an incremental copy to --out
  add-text-page  append a Unicode text page (WinAnsi Helvetica, or generated Type 3 fonts with /ActualText) and write an incremental copy to --out
  add-image-page  append a page drawing an RGB8, Gray8 or JPEG image and write an incremental copy to --out
  associated-files  catalog and page /AF associated file specifications
  associated-file-data  extract one associated file /AF stream
  intents  catalog /OutputIntents with subtype, identifiers and profile
  output-profile  extract an output intent /DestOutputProfile stream
  set-metadata  replace the catalog XMP packet and write an incremental copy to --out
  set-metadata-fields  update structured XMP fields and write an incremental copy to --out
  viewer  catalog /ViewerPreferences flags and display modes
  set-info  update trailer /Info fields and write an incremental copy to --out
  linearization  first-object /Linearized dictionary fields
  set-page-labels  write one /PageLabels range, or ranges from a JSON array, and an incremental copy to --out
  requirements  catalog /Requirements document requirement entries
  set-requirements  replace catalog /Requirements from a JSON array and write an incremental copy
  clear-requirements  remove catalog /Requirements and write an incremental copy
  set-measurement  write a page rectilinear /Measure from JSON and write an incremental copy
  clear-measurement  remove a page /Measure and write an incremental copy
  set-geospatial  write a page geospatial /Measure from JSON and write an incremental copy
  clear-geospatial  remove a page /GEO /Measure and write an incremental copy
  set-piece-info  write one page /PieceInfo application entry with a stream /Private
  clear-piece-info  remove one page /PieceInfo application, or all page piece info
  mark-info  catalog /MarkInfo flags: marked, suspects and user properties
  set-mark-info  write catalog /MarkInfo flags and write an incremental copy
  clear-mark-info  remove catalog /MarkInfo and write an incremental copy
  page-label-ranges  structured catalog /PageLabels rules (start, style, prefix, first)
  page-metadata  print or extract one page's XMP metadata stream (--fields parses it)
  set-page-metadata  attach an XMP metadata stream to one page and write an incremental copy
  clear-page-metadata  remove one page's XMP metadata stream and write an incremental copy
  page-thumbnail  read a page's /Thumb thumbnail metadata or extract its image bytes
  set-page-thumbnail  attach a Flate /DeviceRGB /Thumb image from raw RGB8 bytes and write an incremental copy
  clear-page-thumbnail  remove one page's /Thumb thumbnail and write an incremental copy
  additional-actions  catalog or page /AA additional actions
  collection  catalog /Collection portfolio view, sort and schema fields
  page-group  page /Group transparency group attributes
  set-page-group  set a page /Group dictionary and write an incremental copy
  clear-page-group  remove a page /Group dictionary and write an incremental copy
  page-viewports  page /VP viewport array: bounding boxes, names, measures and opaque PtData
  set-page-viewports  replace a page /VP viewport array from JSON and write an incremental copy
  clear-page-viewports  remove a page /VP viewport array and write an incremental copy
  set-transition-effect  set /Dm, /M and /Di on a page transition and write an incremental copy
  set-field-metadata  set or clear a form field /TU, /TM, /RV or /DS and write an incremental copy
  set-field-actions  set or clear a form field /AA additional actions and write an incremental copy
  clear-field-actions  remove a form field /AA dictionary and write an incremental copy
  set-form-calculation-order  replace /AcroForm /CO field calculation order from a JSON array
  clear-form-calculation-order  remove /AcroForm /CO and write an incremental copy
  set-field-appearance  set one widget /MK appearance characteristics and write an incremental copy
  clear-field-appearance  remove one widget /MK dictionary and write an incremental copy
  set-optional-content-default  replace the /OCProperties /D default configuration (including /Order, /RBGroups, /Locked and /ListMode layout entries) and write an incremental copy
  set-optional-content-group-usage  set or clear one optional-content group's /Usage dictionary and write an incremental copy
  add-text-field  create a text field widget with an appearance and write an incremental copy
  add-checkbox-field  create a checkbox field widget with appearances and write an incremental copy
  add-choice-field  create a choice field widget with options and an appearance and write an incremental copy
  add-radio-group  create a radio button group with per-option appearances and write an incremental copy
  add-signature-field  create a signature field widget and write an incremental copy
  set-attachment-params  write an embedded file's /Subtype and /Params metadata and write an incremental copy
  remove-form-field  remove a form field, its widgets and calculation-order entries and write an incremental copy
  set-annotation-properties  set or clear annotation review state, highlight mode, line endings, line geometry/caption, popup link, layer, rotation, appearance characteristics, text state, creation date, appearance state or stroke/interior colours
  set-annotation-details  set annotation rectangle differences, FreeText or Redact details, or rectilinear/geospatial /Measure from JSON and write an incremental copy
  edit-document-organization  write document parts, article threads, optional-content groups and named configurations with /Order, /RBGroups, /Locked and /ListMode layout entries from JSON
  set-viewer-preferences  write catalog /ViewerPreferences from a JSON file and write an incremental copy
  clear-viewer-preferences  remove catalog /ViewerPreferences and write an incremental copy
  clear-page-labels  remove the catalog /PageLabels tree and write an incremental copy
  set-page-mode  set or clear the catalog /PageMode and write an incremental copy
  set-page-layout  set or clear the catalog /PageLayout and write an incremental copy
  set-language  set the catalog /Lang language tag and write an incremental copy
  clear-language  remove the catalog /Lang entry and write an incremental copy
  set-marked  set or clear the catalog /MarkInfo /Marked flag and write an incremental copy
  set-open-action  point the catalog /OpenAction at a URI, page or named destination and write an incremental copy
  clear-open-action  remove the catalog /OpenAction and write an incremental copy
  xmp     print the raw catalog XMP packet, or write it to --out
  metadata-fields  parsed XMP metadata fields
  extensions  catalog /Extensions developer extension entries
  attachments  list embedded files, extract one with --extract, or verify /Params size and MD5 with --verify
  attach  embed a file by name and write an incremental copy to --out
  update-attachment  replace an embedded file's bytes, /Desc and /AFRelationship and write an incremental copy to --out
  remove-attachment  remove an embedded file and its catalog/page /AF associations and write an incremental copy to --out
  remove-page-attachment  remove one page's /AF association for an embedded file and write an incremental copy to --out
  remove-annotation-attachment  remove one annotation's /AF association for an embedded file and write an incremental copy to --out
  images  image XObjects and inline images used by selected pages; --extract writes one image's bytes to --out
  fonts   font resources: subtype, base font, encoding, program, widths and descendants; --extract writes one program
  text    extracted text; page 1 unless --page or --all is given
  spans   extracted text lines with page-space bounding boxes
  glyphs  painted glyphs with position, advance and font size
  search  find a phrase and print each match's page, text and rectangle
  measurements  page and annotation measurement dictionaries
  transparency  whether pages request transparency
  page-labels  the page labels of every page
  page-content  decoded content streams of selected pages
  page-content-count  number of content streams on each selected page
  replace-page-content  replace one page's /Contents with the raw bytes of --content-file
  append-page-content  append one content stream to a page and write an incremental copy
  prepend-page-content  prepend one content stream to a page and write an incremental copy
  clear-page-content  remove one page's /Contents, keeping boxes and resources, and write an incremental copy
  geospatial  a page's /GEO measure bounds, coordinate systems and points
  set-box  set one page /MediaBox, /CropBox, /TrimBox, /BleedBox or /ArtBox and write an incremental copy to --out
  document-id  trailer /ID permanent and changing hex strings
  limits  active decoded-stream, object and page limits plus repair state
  contains-object  whether an object number exists in the cross-reference table
  xref-summary  counts of free, in-use and compressed cross-reference entries
  stream-offset  file offset of a stream object's payload when all bytes are in the file
  page-at  pages whose media box contains the given point
  page-rotation  each page's effective /Rotate in degrees
  check   open, decode and extract every page, and report what fails
          (--strict adds the structural checks of docs/plans/validation.md)
  render  rasterise one page to a PNG (--page, default 1; --scale device
          pixels per point, default 1.0; --region x0,y0,x1,y1 crops to device
          pixels of that scaled page raster, origin top-left; --out the PNG
          path, required; --json reports size, region and report)
  rotate  set one page's /Rotate (a multiple of 90 degrees) and write an
          updated copy to --out

Options:
  --password <pw>, -p <pw>   password for an encrypted document
  --page <n>, -n <n>         page for page-selecting commands and `render`,
                             counting from 1
  --all, -a                  every page for page-selecting commands
  --json                     machine-readable output (`render`: file, page,
                             scale, width, height, out, region and report)
  --strict                   `check` only: add the structural checks
  --profile <name>           `check` only: validate a conformance profile
                             (`pdfa-1b`, `pdfa-2b`, `pdfa-3b` or `pdfa-4`);
                             a wrong name is a usage error
  --scale <f>                `render` only: device pixels per PDF point (default 1.0)
  --region <x0,y0,x1,y1>     `render` only: crop to device pixels [x0,x1) x
                             [y0,y1) of the full-page raster at `--scale`
                             (whole non-negative pixels, origin top-left)
  --out <path>               `render` only: where to write the PNG (required)
  --help, -h                 this help
  --version, -V              version

  Exit codes:
  0  success
  1  the command line is wrong, or `check --strict` found structural findings
  2  the file could not be read, decrypted, parsed or interpreted
";
