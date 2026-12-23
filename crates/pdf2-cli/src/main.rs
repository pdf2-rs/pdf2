//! `pdf2` — command-line front end for the `pdf2` crate.
//!
//! The binary is deliberately dependency-free: argument parsing, JSON output
//! and the commands are all hand-written so that the CLI brings no third-party
//! code. Every failure becomes a message on stderr and an exit code — 1 for a
//! bad command line, 2 for a file that cannot be read, decrypted, parsed or
//! interpreted — and never a panic.

mod annotations_edit;
mod args;
mod args_annotations;
mod args_authoring;
mod args_document_authoring;
mod args_extra;
mod args_links;
mod args_metadata;
mod args_named_destinations;
mod args_outlines;
mod args_page_presentation;
mod args_pdf2_catalog;
mod args_wave11;
mod args_wave9;
mod authoring_command;
mod authoring_document;
mod authoring_edit;
mod authoring_json;
mod authoring_pdf2_catalog;
mod authoring_presentation;
mod authoring_wave11;
mod authoring_wave11_json;
mod commands;
mod inspect;
mod inspect_fonts;
mod inspect_images;
mod inspect_inline;
mod json;
mod json_parse;
mod metadata_edit;
mod outlines_edit;
mod validate;
mod validate_action_rules;
mod validate_actions;
mod validate_clauses;
mod validate_colour;
mod validate_composite;
mod validate_content;
mod validate_embedded;
mod validate_embedded_pdfa;
mod validate_font_encoding;
mod validate_fonts;
mod validate_forms;
mod validate_halftone;
mod validate_icc;
mod validate_icc_identity;
mod validate_info;
mod validate_inline;
mod validate_intent;
mod validate_limits;
mod validate_metadata;
mod validate_objects;
mod validate_oc;
mod validate_pdfa4;
mod validate_prohibited;
mod validate_separation;
mod validate_structure;
mod validate_utf8_names;
mod validate_value_limits;
mod validate_xmp_encoding;

use std::process::ExitCode;

use args::{Command, Failure};

const USAGE: &str = "\
pdf2 — inspect PDF 2.0 files

Usage:
  pdf2 info <file> [--password <pw>] [--json]
  pdf2 permissions <file> [--password <pw>] [--json]
  pdf2 pages <file> [--password <pw>] [--json]
  pdf2 remove-page <file> --page <n> --out <path> [--password <pw>]
  pdf2 declared-pages <file> [--password <pw>] [--json]
  pdf2 annotations <file> [--password <pw>] [--json]
  pdf2 add-link <file> --page <n> --rect <x0> <y0> <x1> <y1> (--uri <uri> | --dest-page <n> [--fit | --xyz <left> <top> <zoom>] | --named-dest <name>) --out <path> [--password <pw>] [--json]
  pdf2 add-annotation <file> --page <n> --kind <highlight|underline|strikeout|text|freetext|square|circle|line> --rect <x0> <y0> <x1> <y1> [--contents <text>] [--color <r> <g> <b>] [--title <text>] [--subject <text>] [--opacity <f>] [--unique-name <text>] [--modified <date>] [--blend-mode <name>] [--interior-color <r> <g> <b>] [--border-style <S|D|B|I>] [--border-width <f>] --out <path> [--password <pw>] [--json]
  pdf2 remove-annotation <file> --page <n> --index <n> --out <path> [--password <pw>] [--json]
  pdf2 clear-annotations <file> (--page <n> | --all) --out <path> [--password <pw>] [--json]
  pdf2 forms <file> [--password <pw>] [--json]
  pdf2 field-choices <file> <name> [--password <pw>] [--json]
  pdf2 form-field <file> <name> [--password <pw>] [--json]
  pdf2 fill <file> <field> <value> --out <path> [--need-appearances] [--password <pw>]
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
  pdf2 set-field-flag <file> <field> --flag <read-only|required|no-export|multiline|comb> [--off] --out <path> [--password <pw>]
  pdf2 destinations <file> [--password <pw>] [--json]
  pdf2 fragment <file> <uri> [--password <pw>] [--json]
  pdf2 open-action <file> [--password <pw>] [--json]
  pdf2 parts <file> [--password <pw>] [--json]
  pdf2 stream-data <file> <object> [--password <pw>] [--json]
  pdf2 pieces <file> [--page <n> | --all] [--password <pw>] [--json]
  pdf2 page-units <file> [--password <pw>] [--json]
  pdf2 page-boxes <file> [--page <n> | --all] [--password <pw>] [--json]
  pdf2 add-page <file> [--content <stream>] --out <path> [--password <pw>]
  pdf2 associated-files <file> [--password <pw>] [--json]
  pdf2 associated-file-data <file> [--index <n>] --out <path> [--password <pw>] [--json]
  pdf2 intents <file> [--password <pw>] [--json]
  pdf2 output-profile <file> [--index <n>] --out <path> [--password <pw>] [--json]
  pdf2 set-metadata <file> <xmp-file> --out <path> [--password <pw>]
  pdf2 set-metadata-fields <file> [--title <s>] [--creator <s>] [--description <s>] [--producer <s>] [--create-date <d>] [--modify-date <d>] --out <path> [--password <pw>] [--json]
  pdf2 viewer <file> [--password <pw>] [--json]
  pdf2 set-info <file> [--title <s>] [--author <s>] [--subject <s>] [--keywords <s>] [--creator <s>] [--producer <s>] [--creation-date <d>] [--mod-date <d>] --out <path> [--password <pw>]
  pdf2 linearization <file> [--password <pw>] [--json]
  pdf2 set-page-labels <file> --start <n> [--style <D|R|r|A|a>] [--prefix <text>] [--first <n>] --out <path> [--password <pw>]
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
  pdf2 page-metadata <file> --page <n> [--out <path>] [--password <pw>] [--json]
  pdf2 set-page-metadata <file> --page <n> <xmp-file> --out <path> [--password <pw>] [--json]
  pdf2 clear-page-metadata <file> --page <n> --out <path> [--password <pw>] [--json]
  pdf2 additional-actions <file> [--page <n>] [--password <pw>] [--json]
  pdf2 collection <file> [--password <pw>] [--json]
  pdf2 page-group <file> --page <n> [--password <pw>] [--json]
  pdf2 set-page-group <file> --page <n> [--color-space <name>] [--isolated] [--knockout] --out <path> [--password <pw>] [--json]
  pdf2 clear-page-group <file> --page <n> --out <path> [--password <pw>] [--json]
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
  pdf2 attachments <file> [--extract <name> [--out <path>]] [--password <pw>] [--json]
  pdf2 attach <file> <name> <payload> [--description <text>] --out <path> [--password <pw>]
  pdf2 images <file> [--page <n> | --all] [--password <pw>] [--json]
  pdf2 fonts <file> [--page <n> | --all] [--password <pw>] [--json]
  pdf2 text <file> [--page <n> | --all] [--password <pw>] [--json]
  pdf2 spans <file> [--page <n> | --all] [--password <pw>] [--json]
  pdf2 glyphs <file> [--page <n> | --all] [--password <pw>] [--json]
  pdf2 search <file> <text> [--password <pw>] [--json]
  pdf2 measurements <file> [--page <n> | --all] [--password <pw>] [--json]
  pdf2 transparency <file> [--page <n> | --all] [--password <pw>] [--json]
  pdf2 page-labels <file> [--password <pw>] [--json]
  pdf2 page-content <file> [--page <n> | --all] [--password <pw>] [--json]
  pdf2 page-content-count <file> [--page <n> | --all] [--password <pw>] [--json]
  pdf2 geospatial <file> [--page <n> | --all] [--password <pw>] [--json]
  pdf2 set-box <file> --page <n> --box <media|crop|trim|bleed|art> --rect <x0> <y0> <x1> <y1> --out <path> [--password <pw>]
  pdf2 document-id <file> [--password <pw>] [--json]
  pdf2 limits <file> [--password <pw>] [--json]
  pdf2 contains-object <file> <object> [--password <pw>] [--json]
  pdf2 xref-summary <file> [--password <pw>] [--json]
  pdf2 stream-offset <file> <object> [--password <pw>] [--json]
  pdf2 page-at <file> <x> <y> [--password <pw>] [--json]
  pdf2 page-rotation <file> [--page <n> | --all] [--password <pw>] [--json]
  pdf2 check <file> [--strict] [--profile pdfa-1b|pdfa-2b|pdfa-3b|pdfa-4] [--password <pw>] [--json]
  pdf2 render <file> [--page <n>] [--scale <f>] --out <path> [--password <pw>]
  pdf2 rotate <file> --page <n> --degrees <d> --out <path> [--password <pw>]
  pdf2 --help
  pdf2 --version

Commands:
  permissions  decoded /P permission bits, or unencrypted
  info    document version, page count, encryption and metadata state
  pages   every page: object id, media box, crop box, rotation, content ids, label
  remove-page  delete one page and write an incremental copy to --out
  declared-pages  declared /Pages /Count and actual page count
  annotations  every page annotation: subtype, rectangle, contents and flags
  add-link  add a URI, GoTo or named-destination link annotation and write an incremental copy to --out
  add-annotation  add a markup, text, shape or line annotation and write an incremental copy to --out
  remove-annotation  remove one annotation by its one-based page index and write an incremental copy to --out
  clear-annotations  remove every annotation from one page or all pages and write an incremental copy to --out
  forms   AcroForm fields: name, kind, value and flags
  field-choices  list /Opt options of a named choice field
  form-field  details of one named AcroForm field
  fill    set a text or choice field value and write an incremental copy to --out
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
  stream-data  decoded bytes of one object stream
  pieces  /PieceInfo application entries for selected pages
  page-units  each page's effective /UserUnit and media-box dimensions
  page-boxes  effective media, crop, trim, bleed and art boxes
  add-page  append a page (with optional content stream) and write an incremental copy to --out
  associated-files  catalog and page /AF associated file specifications
  associated-file-data  extract one associated file /AF stream
  intents  catalog /OutputIntents with subtype, identifiers and profile
  output-profile  extract an output intent /DestOutputProfile stream
  set-metadata  replace the catalog XMP packet and write an incremental copy to --out
  set-metadata-fields  update structured XMP fields and write an incremental copy to --out
  viewer  catalog /ViewerPreferences flags and display modes
  set-info  update trailer /Info fields and write an incremental copy to --out
  linearization  first-object /Linearized dictionary fields
  set-page-labels  write one /PageLabels range and an incremental copy to --out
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
  page-metadata  print or extract one page's XMP metadata stream
  set-page-metadata  attach an XMP metadata stream to one page and write an incremental copy
  clear-page-metadata  remove one page's XMP metadata stream and write an incremental copy
  additional-actions  catalog or page /AA additional actions
  collection  catalog /Collection portfolio view, sort and schema fields
  page-group  page /Group transparency group attributes
  set-page-group  set a page /Group dictionary and write an incremental copy
  clear-page-group  remove a page /Group dictionary and write an incremental copy
  set-transition-effect  set /Dm, /M and /Di on a page transition and write an incremental copy
  set-field-metadata  set or clear a form field /TU, /TM, /RV or /DS and write an incremental copy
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
  attachments  list embedded files, or extract one with --extract
  attach  embed a file by name and write an incremental copy to --out
  images  image XObjects and inline images used by selected pages
  fonts   font resources: subtype, base font, encoding, program, widths and descendants
  text    extracted text; page 1 unless --page or --all is given
  spans   extracted text lines with page-space bounding boxes
  glyphs  painted glyphs with position, advance and font size
  search  find a phrase and print each match's page, text and rectangle
  measurements  page and annotation measurement dictionaries
  transparency  whether pages request transparency
  page-labels  the page labels of every page
  page-content  decoded content streams of selected pages
  page-content-count  number of content streams on each selected page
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
          pixels per point, default 1.0; --out the PNG path, required)
  rotate  set one page's /Rotate (a multiple of 90 degrees) and write an
          updated copy to --out

Options:
  --password <pw>, -p <pw>   password for an encrypted document
  --page <n>, -n <n>         page for page-selecting commands and `render`,
                             counting from 1
  --all, -a                  every page for page-selecting commands
  --json                     machine-readable output
  --strict                   `check` only: add the structural checks
  --profile <name>           `check` only: validate a conformance profile
                             (`pdfa-1b`, `pdfa-2b`, `pdfa-3b` or `pdfa-4`);
                             a wrong name is a usage error
  --scale <f>                `render` only: device pixels per PDF point (default 1.0)
  --out <path>               `render` only: where to write the PNG (required)
  --help, -h                 this help
  --version, -V              version

  Exit codes:
  0  success
  1  the command line is wrong, or `check --strict` found structural findings
  2  the file could not be read, decrypted, parsed or interpreted
";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match run(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            eprintln!("error: {}", failure.message());
            if matches!(failure, Failure::Usage(_)) {
                eprintln!("\n{USAGE}");
            }
            ExitCode::from(failure.exit_code())
        }
    }
}

fn run(arguments: &[String]) -> Result<(), Failure> {
    match args::parse(arguments)? {
        Command::Help => {
            print!("{USAGE}");
            Ok(())
        }
        Command::Version => {
            println!("pdf2-cli {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Command::Info(run) => commands::info(&run),
        Command::Permissions(run) => commands::permissions(&run),
        Command::Pages(run) => commands::pages(&run),
        Command::RemovePage { run, page, out } => commands::remove_page(&run, page, &out),
        Command::DeclaredPages(run) => commands::declared_pages(&run),
        Command::Annotations(run) => commands::annotations(&run),
        Command::AddLink(spec) => annotations_edit::add_link(&spec),
        Command::AddAnnotation(spec) => annotations_edit::add_annotation(&spec),
        Command::RemoveAnnotation(spec) => annotations_edit::remove_annotation(&spec),
        Command::ClearAnnotations(spec) => annotations_edit::clear_annotations(&spec),
        Command::Forms(run) => commands::forms(&run),
        Command::FieldChoices { run, name } => commands::field_choices(&run, &name),
        Command::FormField { run, name } => commands::form_field(&run, &name),
        Command::Fill {
            run,
            field,
            value,
            need_appearances,
            out,
        } => commands::fill(&run, &field, &value, need_appearances, &out),
        Command::Links(run) => commands::links(&run),
        Command::SetButton {
            run,
            field,
            state,
            out,
        } => commands::set_button(&run, &field, &state, &out),
        Command::Outlines(run) => commands::outlines(&run),
        Command::SetOutlines { run, outlines, out } => {
            outlines_edit::set_outlines(&run, &outlines, &out)
        }
        Command::SetDefault {
            run,
            field,
            value,
            out,
        } => commands::set_default(&run, &field, &value, &out),
        Command::Structure(run) => commands::structure(&run),
        Command::SetFieldFlag {
            run,
            field,
            flag,
            on,
            out,
        } => commands::set_field_flag(&run, &field, &flag, on, &out),
        Command::Destinations(run) => commands::destinations(&run),
        Command::Fragment { run, uri } => commands::fragment(&run, &uri),
        Command::OpenAction(run) => commands::open_action(&run),
        Command::Parts(run) => commands::parts(&run),
        Command::StreamData { run, number } => commands::stream_data(&run, number),
        Command::Pieces { run, selection } => commands::pieces(&run, selection),
        Command::PageUnits(run) => commands::page_units(&run),
        Command::PageBoxes { run, selection } => commands::page_boxes(&run, selection),
        Command::AddPage { run, content, out } => {
            commands::add_page(&run, content.as_deref(), &out)
        }
        Command::AssociatedFiles(run) => commands::associated_files(&run),
        Command::AssociatedFileData { run, index, out } => {
            commands::associated_file_data(&run, index, &out)
        }
        Command::Intents(run) => commands::intents(&run),
        Command::OutputProfile { run, index, out } => commands::output_profile(&run, index, &out),
        Command::SetMetadata { run, xmp, out } => commands::set_metadata(&run, &xmp, &out),
        Command::SetMetadataFields { run, fields, out } => {
            metadata_edit::set_metadata_fields(&run, &fields, &out)
        }
        Command::Viewer(run) => commands::viewer(&run),
        Command::Extra(extra) => args_extra::run(&extra),
        Command::Extra9(extra) => args_wave9::run(&extra),
        Command::SetInfo { run, info, out } => commands::set_info(&run, &info, &out),
        Command::Linearization(run) => commands::linearization(&run),
        Command::SetPageLabels {
            run,
            start,
            style,
            prefix,
            first,
            out,
        } => commands::set_page_labels(
            &run,
            start,
            style.as_deref(),
            prefix.as_deref(),
            first,
            &out,
        ),
        Command::Requirements(run) => commands::requirements(&run),
        Command::Xmp { run, out } => commands::xmp(&run, out.as_deref()),
        Command::MetadataFields(run) => commands::metadata_fields(&run),
        Command::Extensions(run) => commands::extensions(&run),
        Command::Attachments { run, extract, out } => {
            commands::attachments(&run, extract.as_deref(), out.as_deref())
        }
        Command::Attach {
            run,
            name,
            payload,
            description,
            relationship,
            document,
            out,
        } => commands::attach(
            &run,
            &name,
            &payload,
            description.as_deref(),
            relationship.as_deref(),
            document,
            &out,
        ),
        Command::Text { run, selection } => commands::text(&run, selection),
        Command::Spans { run, selection } => commands::spans(&run, selection),
        Command::Glyphs { run, selection } => commands::glyphs(&run, selection),
        Command::Search { run, needle } => commands::search(&run, &needle),
        Command::Measurements { run, selection } => commands::measurements(&run, selection),
        Command::Transparency { run, selection } => commands::transparency(&run, selection),
        Command::PageLabels(run) => commands::page_labels(&run),
        Command::PageContent { run, selection } => commands::page_content(&run, selection),
        Command::PageContentCount { run, selection } => {
            commands::page_content_count(&run, selection)
        }
        Command::Geospatial { run, selection } => commands::geospatial(&run, selection),
        Command::SetBox {
            run,
            page,
            box_name,
            rect,
            out,
        } => commands::set_box(&run, page, &box_name, rect, &out),
        Command::DocumentId(run) => commands::document_id(&run),
        Command::Limits(run) => commands::limits(&run),
        Command::ContainsObject { run, number } => commands::contains_object(&run, number),
        Command::XrefSummary(run) => commands::xref_summary(&run),
        Command::StreamOffset { run, number } => commands::stream_offset(&run, number),
        Command::PageAt { run, x, y } => commands::page_at(&run, x, y),
        Command::PageRotation { run, selection } => commands::page_rotation(&run, selection),
        Command::Check { run, strict } => commands::check(&run, strict),
        Command::Render {
            run,
            page,
            scale,
            out,
        } => commands::render(&run, page, scale, &out),
        Command::Rotate {
            run,
            page,
            degrees,
            out,
        } => commands::rotate(&run, page, degrees, &out),
        Command::Inspect(command) => inspect::run(&command),
        Command::Authoring(command) => authoring_edit::run(&command),
    }
}
