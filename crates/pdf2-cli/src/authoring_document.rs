//! Execution of catalog and page-label authoring commands.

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

/// Write catalog `/ViewerPreferences` from a JSON file.
pub(crate) fn set_viewer_preferences(
    run: &Run,
    preferences_file: &Path,
    out: &Path,
) -> Result<(), Failure> {
    let preferences = load_json(preferences_file, authoring_json::viewer_preferences)?;
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_viewer_preferences(&preferences)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "viewer preferences set")
}

/// Remove catalog `/ViewerPreferences`.
pub(crate) fn clear_viewer_preferences(run: &Run, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.clear_viewer_preferences()
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "viewer preferences cleared")
}

/// Remove the catalog `/PageLabels` number tree.
pub(crate) fn clear_page_labels(run: &Run, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.clear_page_labels().map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "page labels cleared")
}

/// Set or clear the catalog `/PageMode`.
pub(crate) fn set_page_mode(run: &Run, mode: Option<&str>, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_document_page_mode(mode)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    match mode {
        Some(mode) => written(run, out, &format!("page mode set to {mode}")),
        None => written(run, out, "page mode cleared"),
    }
}

/// Set or clear the catalog `/PageLayout`.
pub(crate) fn set_page_layout(run: &Run, layout: Option<&str>, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_document_page_layout(layout)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    match layout {
        Some(layout) => written(run, out, &format!("page layout set to {layout}")),
        None => written(run, out, "page layout cleared"),
    }
}
