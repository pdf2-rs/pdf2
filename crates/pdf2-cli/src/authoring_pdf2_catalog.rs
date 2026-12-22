//! Execution of catalog `/Extensions` and `/OutputIntents` authoring.

use std::path::Path;

use pdf2::MutableDocument;

use crate::args::{Failure, Run};
use crate::authoring_edit::{load_json, save_and_write};
use crate::authoring_json;
use crate::commands::{at, display, open, path_text};
use crate::json;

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

/// Replace catalog `/Extensions` from a JSON array.
pub(crate) fn set_extensions(run: &Run, file: &Path, out: &Path) -> Result<(), Failure> {
    let extensions = load_json(file, authoring_json::extensions)?;
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_developer_extensions(&extensions)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"extensions\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            extensions.len(),
        );
    } else if extensions.is_empty() {
        println!("wrote {}: extensions cleared", path_text(out));
    } else {
        println!(
            "wrote {}: {} extension(s)",
            path_text(out),
            extensions.len()
        );
    }
    Ok(())
}

/// Remove catalog `/Extensions`.
pub(crate) fn clear_extensions(run: &Run, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.clear_developer_extensions()
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "extensions cleared")
}

/// Replace catalog `/OutputIntents` from a JSON array and profile files.
pub(crate) fn set_output_intents(run: &Run, file: &Path, out: &Path) -> Result<(), Failure> {
    let mut intents = load_json(file, authoring_json::output_intents)?;
    for intent in &mut intents {
        if let Some(path) = &intent.profile_path {
            let bytes = std::fs::read(path)
                .map_err(|error| Failure::input(format!("{}: {error}", path_text(path))))?;
            intent.entry.profile = Some(bytes);
        }
    }
    let entries: Vec<_> = intents.into_iter().map(|intent| intent.entry).collect();
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_output_intents(&entries)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"outputIntents\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            entries.len(),
        );
    } else if entries.is_empty() {
        println!("wrote {}: output intents cleared", path_text(out));
    } else {
        println!(
            "wrote {}: {} output intent(s)",
            path_text(out),
            entries.len()
        );
    }
    Ok(())
}

/// Remove catalog `/OutputIntents`.
pub(crate) fn clear_output_intents(run: &Run, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.clear_output_intents()
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "output intents cleared")
}
