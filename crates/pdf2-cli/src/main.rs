//! `pdf2` — command-line front end for the `pdf2` crate.
//!
//! The binary is deliberately dependency-free: argument parsing, JSON output
//! and the commands are all hand-written so that the CLI brings no third-party
//! code. Every failure becomes a message on stderr and an exit code — 1 for a
//! bad command line, 2 for a file that cannot be read, decrypted, parsed or
//! interpreted — and never a panic.
mod action_detail_json;
mod annotations_edit;
mod args;
mod args_annotation_appearance;
mod args_annotations;
mod args_authoring;
mod args_document_authoring;
mod args_extra;
mod args_flatten;
mod args_image_page;
mod args_links;
mod args_metadata;
mod args_named_destinations;
mod args_outlines;
mod args_page_content;
mod args_page_labels;
mod args_page_presentation;
mod args_page_thumbnail;
mod args_page_viewports;
mod args_pdf2_catalog;
mod args_render;
mod args_text_page;
mod args_watermark;
mod args_wave11;
mod args_wave12;
mod args_wave13;
mod args_wave16;
mod args_wave17;
mod args_wave18;
mod args_wave19;
mod args_wave19_pages;
mod args_wave20;
mod args_wave21;
mod args_wave22;
mod args_wave24;
mod args_wave25;
mod args_wave9;
mod attachment_verify;
mod authoring_command;
mod authoring_document;
mod authoring_edit;
mod authoring_json;
mod authoring_page_content;
mod authoring_page_labels;
mod authoring_pdf2_catalog;
mod authoring_presentation;
mod authoring_wave11;
mod authoring_wave11_json;
mod authoring_wave12;
mod authoring_wave12_json;
mod authoring_wave13;
mod authoring_wave13_json;
mod authoring_wave16;
mod authoring_wave16_json;
mod authoring_wave17;
mod authoring_wave17_json;
mod authoring_wave21;
mod authoring_wave21_json;
mod authoring_wave22;
mod authoring_wave22_json;
mod authoring_wave24;
mod authoring_wave25;
mod catalog_permissions_json;
mod commands;
mod encryption_json;
mod form_data;
mod form_defaults;
mod forms_command;
mod image_page_edit;
mod info_extras;
mod inspect;
mod inspect_fonts;
mod inspect_images;
mod intents_command;
mod json;
mod json_parse;
mod layers;
mod metadata_edit;
mod oc_layout_json;
mod outlines_edit;
mod page_prepress_json;
mod render_command;
mod term;
mod text_page_edit;
mod usage;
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
mod validate_info_xmp;
mod validate_inline;
mod validate_intent;
mod validate_limits;
mod validate_metadata;
mod validate_objects;
mod validate_oc;
mod validate_pdfa4;
mod validate_profiles;
mod validate_prohibited;
mod validate_separation;
mod validate_structure;
mod validate_utf8_names;
mod validate_value_limits;
mod validate_wave12;
mod validate_wave13;
mod validate_wave14;
mod validate_wave15;
mod validate_wave18;
mod validate_wave19;
mod validate_wave20;
mod validate_wave21;
mod validate_wave22;
mod validate_wave24;
mod validate_wave25;
mod validate_wave26;
mod validate_xmp;
mod validate_xmp_encoding;
mod validate_xmp_packet;
mod watermark_edit;
mod wave18_edit;
mod wave19_edit;
mod wave20_edit;
use std::process::ExitCode;

use args::{Command, Failure};
use usage::USAGE;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match run(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            eprintln!("error: {}", term::safe(failure.message()));
            if matches!(failure, Failure::Usage(_)) {
                eprintln!("\n{USAGE}");
            }
            ExitCode::from(failure.exit_code())
        }
    }
}

fn run(arguments: &[String]) -> Result<(), Failure> {
    if let Some(name) = arguments.first()
        && crate::form_data::is_command(name)
    {
        return crate::form_data::run(arguments);
    }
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
        Command::Annotations(spec) => crate::args_annotation_appearance::run(&spec),
        Command::WatermarkAnnotations(spec) => watermark_edit::watermark_annotations(&spec),
        Command::AddLink(spec) => annotations_edit::add_link(&spec),
        Command::AddAnnotation(spec) => annotations_edit::add_annotation(&spec),
        Command::RemoveAnnotation(spec) => annotations_edit::remove_annotation(&spec),
        Command::ClearAnnotations(spec) => annotations_edit::clear_annotations(&spec),
        Command::FlattenAnnotations(spec) => annotations_edit::flatten_annotations(&spec),
        Command::Wave18(command) => wave18_edit::run(&command),
        Command::Wave19(command) => wave19_edit::run(&command),
        Command::Wave20(command) => wave20_edit::run(&command),
        Command::Wave22(command) => authoring_wave22::run(&command),
        Command::Wave24(command) => authoring_wave24::run(&command),
        Command::Forms {
            run,
            settings,
            defaults,
        } => forms_command::forms(&run, settings, defaults),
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
        Command::Layers(run) => layers::layers(&run),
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
        Command::Intents(run) => intents_command::intents(&run),
        Command::OutputProfile { run, index, out } => commands::output_profile(&run, index, &out),
        Command::SetMetadata { run, xmp, out } => commands::set_metadata(&run, &xmp, &out),
        Command::SetMetadataFields {
            run,
            fields,
            extras,
            out,
        } => metadata_edit::set_metadata_fields(&run, &fields, &extras, &out),
        Command::Viewer(run) => commands::viewer(&run),
        Command::Extra(extra) => args_extra::run(&extra),
        Command::Extra9(extra) => args_wave9::run(&extra),
        Command::PageViewports(command) => args_page_viewports::run(&command),
        Command::SetInfo {
            run,
            info,
            trapped,
            entries,
            out,
        } => commands::set_info(&run, &info, trapped, &entries, &out),
        Command::Linearization(run) => commands::linearization(&run),
        Command::SetPageLabels(command) => authoring_document::set_page_labels(&command),
        Command::Requirements(run) => commands::requirements(&run),
        Command::Xmp { run, out } => commands::xmp(&run, out.as_deref()),
        Command::MetadataFields(run) => commands::metadata_fields(&run),
        Command::Extensions(run) => commands::extensions(&run),
        Command::Attachments {
            run,
            extract,
            verify,
            out,
        } => commands::attachments(&run, extract.as_deref(), verify.as_deref(), out.as_deref()),
        Command::Attach {
            run,
            name,
            payload,
            description,
            relationship,
            target,
            out,
        } => commands::attach(
            &run,
            &name,
            &payload,
            description.as_deref(),
            relationship.as_deref(),
            &target,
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
            region,
            out,
        } => render_command::render(&run, page, scale, region, &out),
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
