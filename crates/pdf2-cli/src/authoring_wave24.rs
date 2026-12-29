//! Execution for the wave 24 authoring commands: structured actions on form
//! fields and link annotations.

use std::path::Path;

use pdf2::{ActionStep, MutableDocument};

use crate::action_detail_json::action_step_from_json;
use crate::args::{Failure, Run};
use crate::args_wave24::Wave24Command;
use crate::authoring_edit::{load_json, save_and_write};
use crate::commands::{at, display, open, path_text};
use crate::json;
use crate::json_parse::Value;

/// Parse one action object and its optional `next` chain from a JSON spec file.
pub(crate) fn action_spec(value: &Value) -> Result<ActionStep, String> {
    action_step_from_json(value, "action")
}

/// Run one parsed wave 24 command.
pub(crate) fn run(command: &Wave24Command) -> Result<(), Failure> {
    match command {
        Wave24Command::SetField {
            run,
            field,
            spec,
            out,
        } => set_field_action(run, field, spec, out),
        Wave24Command::ClearField { run, field, out } => clear_field_action(run, field, out),
        Wave24Command::AddLink {
            run,
            page,
            rect,
            spec,
            out,
        } => add_link_action(run, *page, *rect, spec, out),
        Wave24Command::SetLink {
            run,
            page,
            index,
            spec,
            out,
        } => set_link_action(run, *page, *index, spec, out),
        Wave24Command::ClearLink {
            run,
            page,
            index,
            out,
        } => clear_link_action(run, *page, *index, out),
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

fn set_field_action(run: &Run, field: &str, spec_file: &Path, out: &Path) -> Result<(), Failure> {
    let action = load_json(spec_file, action_spec)?;
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_field_action_with_next(field, &action)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "field action set")
}

fn clear_field_action(run: &Run, field: &str, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.clear_field_action(field)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "field action cleared")
}

fn add_link_action(
    run: &Run,
    page: usize,
    rect: [f64; 4],
    spec_file: &Path,
    out: &Path,
) -> Result<(), Failure> {
    let action = load_json(spec_file, action_spec)?;
    let rect = pdf2::Rect::new(rect[0], rect[1], rect[2], rect[3]);
    let mut edit = MutableDocument::new(open(run)?);
    edit.add_link_annotation_with_next(page, rect, &action)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "link action added")
}

fn set_link_action(
    run: &Run,
    page: usize,
    index: usize,
    spec_file: &Path,
    out: &Path,
) -> Result<(), Failure> {
    let action = load_json(spec_file, action_spec)?;
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_link_action_with_next(page, index, &action)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "link action set")
}

fn clear_link_action(run: &Run, page: usize, index: usize, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.clear_link_action(page, index)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "link action cleared")
}
