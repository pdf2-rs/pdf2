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

/// Replace catalog named destinations from a JSON array.
pub(crate) fn set_named_destinations(
    run: &Run,
    destinations_file: &Path,
    out: &Path,
) -> Result<(), Failure> {
    let destinations = load_json(destinations_file, authoring_json::named_destinations)?;
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_named_destinations(&destinations)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"destinations\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            destinations.len(),
        );
    } else if destinations.is_empty() {
        println!("wrote {}: named destinations cleared", path_text(out));
    } else {
        println!(
            "wrote {}: {} named destination(s)",
            path_text(out),
            destinations.len()
        );
    }
    Ok(())
}

/// Remove catalog named destinations.
pub(crate) fn clear_named_destinations(run: &Run, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.clear_named_destinations()
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "named destinations cleared")
}

/// Write catalog `/ViewerPreferences` from a JSON file.
pub(crate) fn set_viewer_preferences(
    run: &Run,
    preferences_file: &Path,
    out: &Path,
) -> Result<(), Failure> {
    let (preferences, print, boundaries) =
        load_json(preferences_file, authoring_json::viewer_preferences)?;
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_viewer_preferences(&preferences)
        .map_err(|error| at(run, error))?;
    edit.set_viewer_print_preferences(&print)
        .map_err(|error| at(run, error))?;
    edit.set_viewer_boundary_preferences(&boundaries)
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

/// Set the catalog `/Lang` language tag.
pub(crate) fn set_language(run: &Run, language: &str, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_document_language(language)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, &format!("language set to {language}"))
}

/// Remove the catalog `/Lang` language tag.
pub(crate) fn clear_language(run: &Run, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.clear_document_language()
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "language cleared")
}

/// Set or clear the catalog `/MarkInfo /Marked` flag.
pub(crate) fn set_marked(run: &Run, marked: bool, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_marked(marked).map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    match marked {
        true => written(run, out, "marked flag set"),
        false => written(run, out, "marked flag cleared"),
    }
}

/// Point the catalog `/OpenAction` at a URI or page.
pub(crate) fn set_open_action(
    run: &Run,
    uri: Option<&str>,
    page: Option<usize>,
    destination: Option<&str>,
    out: &Path,
) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    match (uri, page, destination) {
        (Some(uri), None, None) => edit
            .set_open_action_uri(uri)
            .map_err(|error| at(run, error))?,
        (None, Some(page), None) => edit
            .set_open_action_page(page - 1)
            .map_err(|error| at(run, error))?,
        (None, None, Some(name)) => edit
            .set_open_action_destination(name)
            .map_err(|error| at(run, error))?,
        _ => return Err(Failure::usage("set-open-action needs one target")),
    }
    save_and_write(&edit, run, out)?;
    match (uri, page, destination) {
        (Some(uri), _, _) => written(run, out, &format!("open action set to URI `{uri}`")),
        (_, Some(page), _) => written(run, out, &format!("open action set to page {page}")),
        (_, _, Some(name)) => written(
            run,
            out,
            &format!("open action set to named destination `{name}`"),
        ),
        _ => written(run, out, "open action set"),
    }
}

/// Remove the catalog `/OpenAction`.
pub(crate) fn clear_open_action(run: &Run, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.clear_open_action().map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "open action cleared")
}
