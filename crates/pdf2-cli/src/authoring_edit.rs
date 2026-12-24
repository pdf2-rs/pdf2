//! Execution of the grouped authoring commands.

use std::path::Path;

use pdf2::{
    Dictionary, DocumentRequirement, Geospatial, Measurement, MutableDocument, Object, PdfDate,
    Stream,
};

use crate::args::{Failure, Run};
use crate::authoring_command::AuthoringCommand;
use crate::authoring_document;
use crate::authoring_json;
use crate::commands::{at, display, open, option_json, path_text};
use crate::json;
use crate::json_parse::Value;

/// Run one parsed authoring command.
pub fn run(command: &AuthoringCommand) -> Result<(), Failure> {
    if let Some(result) = crate::authoring_wave11::run(command) {
        return result;
    }
    if let Some(result) = crate::authoring_wave12::run(command) {
        return result;
    }
    if let Some(result) = crate::authoring_wave13::run(command) {
        return result;
    }
    if let Some(result) = crate::authoring_wave16::run(command) {
        return result;
    }
    if let Some(result) = crate::authoring_wave17::run(command) {
        return result;
    }
    if let Some(result) = crate::authoring_wave21::run(command) {
        return result;
    }
    match command {
        AuthoringCommand::SetChoice {
            run,
            field,
            values,
            need_appearances,
            out,
        } => set_choice(run, field, values, *need_appearances, out),
        AuthoringCommand::RegenerateFormAppearances { run, out } => {
            regenerate_form_appearances(run, out)
        }
        AuthoringCommand::SetMeasurement {
            run,
            page,
            measure,
            out,
        } => set_measurement(run, *page, measure, out),
        AuthoringCommand::ClearMeasurement { run, page, out } => clear_measurement(run, *page, out),
        AuthoringCommand::SetGeospatial {
            run,
            page,
            geospatial,
            out,
        } => set_geospatial(run, *page, geospatial, out),
        AuthoringCommand::ClearGeospatial { run, page, out } => clear_geospatial(run, *page, out),
        AuthoringCommand::SetRequirements {
            run,
            requirements,
            out,
        } => set_requirements(run, requirements, out),
        AuthoringCommand::ClearRequirements { run, out } => clear_requirements(run, out),
        AuthoringCommand::SetPieceInfo {
            run,
            page,
            application,
            data_file,
            last_modified,
            out,
        } => set_piece_info(
            run,
            *page,
            application,
            data_file,
            last_modified.as_deref(),
            out,
        ),
        AuthoringCommand::ClearPieceInfo {
            run,
            page,
            application,
            out,
        } => clear_piece_info(run, *page, application.as_deref(), out),
        AuthoringCommand::SetNamedDestinations {
            run,
            destinations,
            out,
        } => authoring_document::set_named_destinations(run, destinations, out),
        AuthoringCommand::ClearNamedDestinations { run, out } => {
            authoring_document::clear_named_destinations(run, out)
        }
        AuthoringCommand::SetViewerPreferences {
            run,
            preferences,
            out,
        } => authoring_document::set_viewer_preferences(run, preferences, out),
        AuthoringCommand::ClearViewerPreferences { run, out } => {
            authoring_document::clear_viewer_preferences(run, out)
        }
        AuthoringCommand::ClearPageLabels { run, out } => {
            authoring_document::clear_page_labels(run, out)
        }
        AuthoringCommand::SetPageMode { run, mode, out } => {
            authoring_document::set_page_mode(run, mode.as_deref(), out)
        }
        AuthoringCommand::SetPageLayout { run, layout, out } => {
            authoring_document::set_page_layout(run, layout.as_deref(), out)
        }
        AuthoringCommand::SetLanguage { run, language, out } => {
            authoring_document::set_language(run, language, out)
        }
        AuthoringCommand::ClearLanguage { run, out } => {
            authoring_document::clear_language(run, out)
        }
        AuthoringCommand::SetMarked { run, marked, out } => {
            authoring_document::set_marked(run, *marked, out)
        }
        AuthoringCommand::SetOpenAction {
            run,
            uri,
            page,
            destination,
            out,
        } => authoring_document::set_open_action(
            run,
            uri.as_deref(),
            *page,
            destination.as_deref(),
            out,
        ),
        AuthoringCommand::ClearOpenAction { run, out } => {
            authoring_document::clear_open_action(run, out)
        }
        AuthoringCommand::SetExtensions {
            run,
            extensions,
            out,
        } => crate::authoring_pdf2_catalog::set_extensions(run, extensions, out),
        AuthoringCommand::ClearExtensions { run, out } => {
            crate::authoring_pdf2_catalog::clear_extensions(run, out)
        }
        AuthoringCommand::SetOutputIntents { run, intents, out } => {
            crate::authoring_pdf2_catalog::set_output_intents(run, intents, out)
        }
        AuthoringCommand::ClearOutputIntents { run, out } => {
            crate::authoring_pdf2_catalog::clear_output_intents(run, out)
        }
        AuthoringCommand::SetTransition {
            run,
            page,
            style,
            duration,
            out,
        } => crate::authoring_presentation::set_transition(run, *page, style, *duration, out),
        AuthoringCommand::ClearTransition { run, page, out } => {
            crate::authoring_presentation::clear_transition(run, *page, out)
        }
        AuthoringCommand::SetDuration {
            run,
            page,
            seconds,
            out,
        } => crate::authoring_presentation::set_duration(run, *page, *seconds, out),
        AuthoringCommand::ClearDuration { run, page, out } => {
            crate::authoring_presentation::clear_duration(run, *page, out)
        }
        AuthoringCommand::SetTabOrder {
            run,
            page,
            order,
            out,
        } => crate::authoring_presentation::set_tab_order(run, *page, order, out),
        AuthoringCommand::ClearTabOrder { run, page, out } => {
            crate::authoring_presentation::clear_tab_order(run, *page, out)
        }
        _ => unreachable!("wave 11 authoring commands are dispatched above"),
    }
}

pub(crate) fn save_and_write(edit: &MutableDocument, run: &Run, out: &Path) -> Result<(), Failure> {
    let saved = edit.save_incremental().map_err(|error| at(run, error))?;
    std::fs::write(out, saved)
        .map_err(|error| Failure::input(format!("{}: {}: {error}", display(run), path_text(out))))
}

pub(crate) fn load_json<T>(
    path: &Path,
    convert: fn(&Value) -> Result<T, String>,
) -> Result<T, Failure> {
    let value = authoring_json::read(path)
        .map_err(|error| Failure::input(format!("{}: {error}", path_text(path))))?;
    convert(&value).map_err(|error| Failure::input(format!("{}: {error}", path_text(path))))
}

fn set_choice(
    run: &Run,
    field: &str,
    values: &[String],
    need_appearances: Option<bool>,
    out: &Path,
) -> Result<(), Failure> {
    let selected: Vec<&str> = values.iter().map(String::as_str).collect();
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_choice_with_need_appearances(field, &selected, need_appearances)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        let values = values
            .iter()
            .map(|value| json::string(value))
            .collect::<Vec<_>>()
            .join(",");
        let need = match need_appearances {
            Some(true) => "true",
            Some(false) => "false",
            None => "null",
        };
        println!(
            "{{\"file\":{},\"out\":{},\"field\":{},\"values\":[{}],\"needAppearances\":{need}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            json::string(field),
            values,
        );
    } else if values.is_empty() {
        println!("wrote {}: field `{field}` cleared", path_text(out));
    } else {
        let list = values
            .iter()
            .map(|value| format!("`{value}`"))
            .collect::<Vec<_>>()
            .join(", ");
        println!("wrote {}: field `{field}` set to {list}", path_text(out));
    }
    Ok(())
}

fn regenerate_form_appearances(run: &Run, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.regenerate_form_appearances()
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
        );
    } else {
        println!("wrote {}: form appearances regenerated", path_text(out));
    }
    Ok(())
}

fn set_measurement(run: &Run, page: usize, measure: &Path, out: &Path) -> Result<(), Failure> {
    let measurement: Measurement = load_json(measure, authoring_json::measurement)?;
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_page_measurement(page - 1, Some(&measurement))
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"page\":{},\"subtype\":{},\"scaleRatio\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            page,
            json::string(&measurement.subtype),
            option_json(measurement.scale_ratio.as_deref()),
        );
    } else {
        println!(
            "wrote {}: page {page} measurement `{}` set",
            path_text(out),
            measurement.subtype
        );
    }
    Ok(())
}

fn clear_measurement(run: &Run, page: usize, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.clear_page_measurement(page - 1)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"page\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            page,
        );
    } else {
        println!("wrote {}: page {page} measurement cleared", path_text(out));
    }
    Ok(())
}

fn set_geospatial(
    run: &Run,
    page: usize,
    geospatial_file: &Path,
    out: &Path,
) -> Result<(), Failure> {
    let geospatial: Geospatial = load_json(geospatial_file, authoring_json::geospatial)?;
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_page_geospatial(page - 1, Some(&geospatial))
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"page\":{},\"subtype\":\"GEO\",\"gpts\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            page,
            geospatial.gpts.len(),
        );
    } else {
        println!(
            "wrote {}: page {page} geospatial measure set",
            path_text(out)
        );
    }
    Ok(())
}

fn clear_geospatial(run: &Run, page: usize, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.clear_page_geospatial(page - 1)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"page\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            page,
        );
    } else {
        println!(
            "wrote {}: page {page} geospatial measure cleared",
            path_text(out)
        );
    }
    Ok(())
}

fn set_requirements(run: &Run, file: &Path, out: &Path) -> Result<(), Failure> {
    let requirements: Vec<DocumentRequirement> = load_json(file, authoring_json::requirements)?;
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_requirements(&requirements)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"requirements\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            requirements.len(),
        );
    } else if requirements.is_empty() {
        println!("wrote {}: requirements cleared", path_text(out));
    } else {
        println!(
            "wrote {}: {} requirement(s)",
            path_text(out),
            requirements.len()
        );
    }
    Ok(())
}

fn clear_requirements(run: &Run, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.clear_requirements().map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
        );
    } else {
        println!("wrote {}: requirements cleared", path_text(out));
    }
    Ok(())
}

fn set_piece_info(
    run: &Run,
    page: usize,
    application: &str,
    data_file: &Path,
    last_modified: Option<&str>,
    out: &Path,
) -> Result<(), Failure> {
    let data = std::fs::read(data_file)
        .map_err(|error| Failure::input(format!("{}: {error}", path_text(data_file))))?;
    let date = match last_modified {
        Some(text) => Some(PdfDate::parse(text).map_err(|error| at(run, error))?),
        None => None,
    };
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("EmbeddedFile"));
    let private = Object::Stream(Stream::new(dict, data.clone()));
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_page_piece(page - 1, application, date.as_ref(), Some(private))
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"page\":{},\"application\":{},\"privateType\":\"stream\",\"bytes\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            page,
            json::string(application),
            data.len(),
        );
    } else {
        println!(
            "wrote {}: page {page} piece `{application}` set ({} bytes)",
            path_text(out),
            data.len()
        );
    }
    Ok(())
}

fn clear_piece_info(
    run: &Run,
    page: usize,
    application: Option<&str>,
    out: &Path,
) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    match application {
        Some(application) => edit
            .clear_page_piece(page - 1, application)
            .map_err(|error| at(run, error))?,
        None => edit
            .clear_page_piece_info(page - 1)
            .map_err(|error| at(run, error))?,
    }
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"page\":{},\"application\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            page,
            option_json(application),
        );
    } else if let Some(application) = application {
        println!(
            "wrote {}: page {page} piece `{application}` cleared",
            path_text(out)
        );
    } else {
        println!("wrote {}: page {page} piece info cleared", path_text(out));
    }
    Ok(())
}
