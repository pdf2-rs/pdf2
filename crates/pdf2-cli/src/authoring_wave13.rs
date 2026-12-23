//! Execution for the wave 13 form-field authoring commands.

use std::path::Path;

use pdf2::MutableDocument;

use crate::args::{Failure, Run};
use crate::authoring_command::AuthoringCommand;
use crate::authoring_edit::{load_json, save_and_write};
use crate::authoring_wave13_json as shapes;
use crate::commands::{at, display, open, path_text};
use crate::json;

/// Run a wave 13 form authoring command, or `None` when `command` is another
/// grouped command handled elsewhere.
pub(crate) fn run(command: &AuthoringCommand) -> Option<Result<(), Failure>> {
    let result = match command {
        AuthoringCommand::AddTextField {
            run,
            page,
            spec,
            out,
        } => add_text(run, *page, spec, out),
        AuthoringCommand::AddCheckboxField {
            run,
            page,
            spec,
            out,
        } => add_checkbox(run, *page, spec, out),
        AuthoringCommand::AddChoiceField {
            run,
            page,
            spec,
            out,
        } => add_choice(run, *page, spec, out),
        AuthoringCommand::AddRadioGroup {
            run,
            page,
            spec,
            out,
        } => add_radio(run, *page, spec, out),
        AuthoringCommand::RemoveFormField { run, field, out } => remove(run, field, out),
        _ => return None,
    };
    Some(result)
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

fn add_text(run: &Run, page: usize, spec_file: &Path, out: &Path) -> Result<(), Failure> {
    let (rect, spec) = load_json(spec_file, shapes::text_field)?;
    let mut edit = MutableDocument::new(open(run)?);
    edit.add_text_field(page, rect, &spec)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "text field added")
}

fn add_checkbox(run: &Run, page: usize, spec_file: &Path, out: &Path) -> Result<(), Failure> {
    let (rect, spec) = load_json(spec_file, shapes::checkbox_field)?;
    let mut edit = MutableDocument::new(open(run)?);
    edit.add_checkbox_field(page, rect, &spec)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "checkbox field added")
}

fn add_choice(run: &Run, page: usize, spec_file: &Path, out: &Path) -> Result<(), Failure> {
    let (rect, spec) = load_json(spec_file, shapes::choice_field)?;
    let mut edit = MutableDocument::new(open(run)?);
    edit.add_choice_field(page, rect, &spec)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "choice field added")
}

fn add_radio(run: &Run, page: usize, spec_file: &Path, out: &Path) -> Result<(), Failure> {
    let spec = load_json(spec_file, shapes::radio_group)?;
    let mut edit = MutableDocument::new(open(run)?);
    edit.add_radio_group(page, &spec)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "radio group added")
}

fn remove(run: &Run, field: &str, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.remove_form_field(field)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "form field removed")
}
