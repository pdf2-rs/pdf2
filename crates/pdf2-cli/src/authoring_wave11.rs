//! Execution and JSON shapes for wave 11 authoring commands: additional
//! actions, collections, annotation replies and choice-field options.

use std::path::Path;

use pdf2::{MutableDocument, ReplyKind};

use crate::args::{Failure, Run};
use crate::authoring_command::AuthoringCommand;
use crate::authoring_edit::{load_json, save_and_write};
use crate::authoring_wave11_json as shapes;
use crate::commands::{at, display, open, path_text};
use crate::json;

/// Run a wave 11 authoring command, or `None` when `command` is another
/// grouped command handled elsewhere.
pub(crate) fn run(command: &AuthoringCommand) -> Option<Result<(), Failure>> {
    let result = match command {
        AuthoringCommand::SetAdditionalActions {
            run,
            page,
            actions,
            out,
        } => set_additional_actions(run, *page, actions, out),
        AuthoringCommand::ClearAdditionalActions { run, page, out } => {
            clear_additional_actions(run, *page, out)
        }
        AuthoringCommand::SetCollection {
            run,
            collection,
            out,
        } => set_collection(run, collection, out),
        AuthoringCommand::ClearCollection { run, out } => clear_collection(run, out),
        AuthoringCommand::SetAnnotationReply {
            run,
            page,
            annotation,
            target,
            kind,
            out,
        } => set_annotation_reply(run, *page, *annotation, *target, kind.as_deref(), out),
        AuthoringCommand::ClearAnnotationReply {
            run,
            page,
            annotation,
            out,
        } => clear_annotation_reply(run, *page, *annotation, out),
        AuthoringCommand::SetFieldOptions {
            run,
            field,
            options,
            out,
        } => set_field_options(run, field, options, out),
        AuthoringCommand::ClearFieldOptions { run, field, out } => {
            clear_field_options(run, field, out)
        }
        _ => return None,
    };
    Some(result)
}

/// Report a saved authoring command in text or JSON.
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

/// Replace the catalog or a page `/AA` dictionary from JSON.
pub(crate) fn set_additional_actions(
    run: &Run,
    page: Option<usize>,
    actions_file: &Path,
    out: &Path,
) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    match page {
        None => {
            let actions = load_json(actions_file, shapes::catalog_actions)?;
            edit.set_catalog_additional_actions_detail(&actions)
                .map_err(|error| at(run, error))?;
        }
        Some(page) => {
            let actions = load_json(actions_file, shapes::page_actions)?;
            edit.set_page_additional_actions_detail(page, &actions)
                .map_err(|error| at(run, error))?;
        }
    }
    save_and_write(&edit, run, out)?;
    written(run, out, "additional actions set")
}

/// Remove the catalog or a page `/AA` dictionary.
pub(crate) fn clear_additional_actions(
    run: &Run,
    page: Option<usize>,
    out: &Path,
) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    match page {
        None => edit
            .clear_catalog_additional_actions()
            .map_err(|error| at(run, error))?,
        Some(page) => edit
            .clear_page_additional_actions(page)
            .map_err(|error| at(run, error))?,
    }
    save_and_write(&edit, run, out)?;
    written(run, out, "additional actions cleared")
}

/// Replace the catalog `/Collection` dictionary from JSON.
pub(crate) fn set_collection(run: &Run, collection_file: &Path, out: &Path) -> Result<(), Failure> {
    let collection = load_json(collection_file, shapes::collection)?;
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_collection(&collection)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "collection set")
}

/// Remove the catalog `/Collection` dictionary.
pub(crate) fn clear_collection(run: &Run, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.clear_collection().map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "collection cleared")
}

/// Point one annotation at another with `/IRT` and `/RT`.
pub(crate) fn set_annotation_reply(
    run: &Run,
    page: usize,
    annotation: usize,
    target: usize,
    kind: Option<&str>,
    out: &Path,
) -> Result<(), Failure> {
    let kind = match kind {
        None | Some("reply") | Some("R") | Some("r") => ReplyKind::Reply,
        Some("group") | Some("G") | Some("g") => ReplyKind::Group,
        Some(other) => {
            return Err(Failure::usage(format!(
                "`--type` must be `reply` or `group`, got `{other}`"
            )));
        }
    };
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_page_annotation_reply(page, annotation, target, kind)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "annotation reply set")
}

/// Remove one annotation's `/IRT` and `/RT`.
pub(crate) fn clear_annotation_reply(
    run: &Run,
    page: usize,
    annotation: usize,
    out: &Path,
) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.clear_page_annotation_reply(page, annotation)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "annotation reply cleared")
}

/// Replace one choice field's `/Opt` options from JSON.
pub(crate) fn set_field_options(
    run: &Run,
    field: &str,
    options_file: &Path,
    out: &Path,
) -> Result<(), Failure> {
    let options = load_json(options_file, shapes::field_options)?;
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_field_options(field, &options)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "field options set")
}

/// Remove one choice field's `/Opt` options.
pub(crate) fn clear_field_options(run: &Run, field: &str, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.clear_field_options(field)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "field options cleared")
}
