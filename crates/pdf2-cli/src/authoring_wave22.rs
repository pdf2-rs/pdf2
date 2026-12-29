//! Execution for the wave 22 authoring commands.

use std::path::Path;

use pdf2::{FreeTextProperties, MutableDocument, RedactProperties};

use crate::args::{Failure, Run};
use crate::args_wave22::Wave22Command;
use crate::authoring_edit::{load_json, save_and_write};
use crate::authoring_wave22_json as shapes;
use crate::commands::{at, display, open, path_text};
use crate::json;

pub(crate) fn run(command: &Wave22Command) -> Result<(), Failure> {
    match command {
        Wave22Command::AddPushButtonField {
            run,
            page,
            spec,
            out,
        } => add_push_button(run, *page, spec, out),
        Wave22Command::SetFormDefaults { run, spec, out } => set_form_defaults(run, spec, out),
        Wave22Command::SetAnnotationDetails {
            run,
            page,
            annotation,
            spec,
            out,
        } => set_annotation_details(run, *page, *annotation, spec, out),
    }
}

fn written(run: &Run, out: &Path, action: &str) -> Result<(), Failure> {
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
        );
    } else {
        println!("wrote {}: {action}", path_text(out));
    }
    Ok(())
}

fn add_push_button(run: &Run, page: usize, spec_file: &Path, out: &Path) -> Result<(), Failure> {
    let (rect, spec) = load_json(spec_file, shapes::push_button)?;
    let mut edit = MutableDocument::new(open(run)?);
    edit.add_push_button_field(page, rect, &spec)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "push-button field added")
}

fn set_form_defaults(run: &Run, spec_file: &Path, out: &Path) -> Result<(), Failure> {
    let spec = load_json(spec_file, shapes::form_defaults)?;
    let mut edit = MutableDocument::new(open(run)?);
    if let Some(da) = spec.default_appearance {
        edit.set_form_default_appearance(da.as_deref())
            .map_err(|error| at(run, error))?;
    }
    if let Some(quadding) = spec.quadding {
        edit.set_form_default_quadding(quadding.map(|value| value as i32))
            .map_err(|error| at(run, error))?;
    }
    save_and_write(&edit, run, out)?;
    written(run, out, "form defaults set")
}

fn set_annotation_details(
    run: &Run,
    page: usize,
    annotation: usize,
    spec_file: &Path,
    out: &Path,
) -> Result<(), Failure> {
    let spec = load_json(spec_file, shapes::annotation_details)?;
    let mut edit = MutableDocument::new(open(run)?);
    if let Some(differences) = spec.rect_differences {
        edit.set_page_annotation_rect_differences(page, annotation, differences)
            .map_err(|error| at(run, error))?;
    }
    if let Some(free_text) = spec.free_text {
        let properties = free_text.unwrap_or_else(FreeTextProperties::default);
        edit.set_free_text_annotation(page, annotation, &properties)
            .map_err(|error| at(run, error))?;
    }
    if let Some(redact) = spec.redact {
        let properties = redact.unwrap_or_else(RedactProperties::default);
        edit.set_redact_annotation(page, annotation, &properties)
            .map_err(|error| at(run, error))?;
    }
    if let Some(measure) = spec.measure {
        edit.set_page_annotation_measure(page, annotation, measure.as_ref())
            .map_err(|error| at(run, error))?;
    }
    if let Some(geospatial) = spec.geospatial {
        edit.set_page_annotation_geospatial(page, annotation, geospatial.as_ref())
            .map_err(|error| at(run, error))?;
    }
    save_and_write(&edit, run, out)?;
    written(run, out, "annotation details set")
}
