//! Execution for the wave 16 `set-annotation-properties` command.

use std::path::Path;

use pdf2::MutableDocument;

use crate::args::{Failure, Run};
use crate::authoring_command::AuthoringCommand;
use crate::authoring_edit::{load_json, save_and_write};
use crate::authoring_wave16_json as shapes;
use crate::commands::{at, display, open, path_text};
use crate::json;

/// Run a wave 16 authoring command, or `None` when `command` is another
/// grouped command handled elsewhere.
pub(crate) fn run(command: &AuthoringCommand) -> Option<Result<(), Failure>> {
    let result = match command {
        AuthoringCommand::SetAnnotationProperties {
            run,
            page,
            annotation,
            spec,
            out,
        } => set_properties(run, *page, *annotation, spec, out),
        _ => return None,
    };
    Some(result)
}

fn set_properties(
    run: &Run,
    page: usize,
    annotation: usize,
    spec_file: &Path,
    out: &Path,
) -> Result<(), Failure> {
    let parsed = load_json(spec_file, shapes::properties)?;
    let document = open(run)?;
    let layer = match &parsed.layer {
        None => None,
        Some(None) => Some(None),
        Some(Some(text)) => {
            let content = document
                .optional_content()
                .map_err(|error| at(run, error))?
                .ok_or_else(|| {
                    at(
                        run,
                        pdf2::Error::form("the catalog declares no optional content groups"),
                    )
                })?;
            Some(Some(crate::authoring_wave12::group_id(
                text, &content, run,
            )?))
        }
    };
    let mut edit = MutableDocument::new(document);
    if let Some(state) = &parsed.review_state {
        edit.set_page_annotation_review_state(page, annotation, state.as_ref())
            .map_err(|error| at(run, error))?;
    }
    if let Some(mode) = &parsed.highlight {
        edit.set_page_annotation_highlight_mode(page, annotation, mode.as_deref())
            .map_err(|error| at(run, error))?;
    }
    if let Some(endings) = &parsed.line_endings {
        edit.set_page_annotation_line_endings(page, annotation, endings.as_ref())
            .map_err(|error| at(run, error))?;
    }
    if let Some(line) = &parsed.line {
        edit.set_page_annotation_line_properties(page, annotation, line)
            .map_err(|error| at(run, error))?;
    }
    if let Some(popup) = &parsed.popup {
        match popup {
            Some(popup_index) => edit.set_page_annotation_popup(page, annotation, *popup_index),
            None => edit.clear_page_annotation_popup(page, annotation),
        }
        .map_err(|error| at(run, error))?;
    }
    if let Some(layer) = layer {
        edit.set_page_annotation_optional_content(page, annotation, layer)
            .map_err(|error| at(run, error))?;
    }
    if let Some(rotation) = parsed.rotation {
        edit.set_page_annotation_rotation(page, annotation, rotation)
            .map_err(|error| at(run, error))?;
    }
    if let Some(appearance) = &parsed.appearance {
        edit.set_page_annotation_appearance_characteristics(page, annotation, appearance.as_ref())
            .map_err(|error| at(run, error))?;
    }
    if let Some(points) = &parsed.quad_points {
        edit.set_page_annotation_quad_points(page, annotation, points.as_deref())
            .map_err(|error| at(run, error))?;
    }
    if let Some(color) = parsed.color {
        edit.set_page_annotation_color(page, annotation, color)
            .map_err(|error| at(run, error))?;
    }
    if let Some(color) = parsed.interior_color {
        edit.set_page_annotation_interior_color(page, annotation, color)
            .map_err(|error| at(run, error))?;
    }
    if let Some(state) = &parsed.text_state {
        edit.set_text_annotation_state(page, annotation, state.as_ref())
            .map_err(|error| at(run, error))?;
    }
    if let Some(state) = &parsed.appearance_state {
        edit.set_page_annotation_appearance_state(page, annotation, state.as_deref())
            .map_err(|error| at(run, error))?;
    }
    if let Some(date) = &parsed.creation_date {
        edit.set_page_annotation_creation_date(page, annotation, date.as_deref())
            .map_err(|error| at(run, error))?;
    }
    if let Some(rich_text) = &parsed.rich_text {
        edit.set_page_annotation_rich_text(page, annotation, rich_text.as_deref())
            .map_err(|error| at(run, error))?;
    }
    if let Some(actions) = &parsed.additional_actions {
        match actions {
            Some(actions) => edit.set_page_annotation_additional_actions(page, annotation, actions),
            None => edit.clear_page_annotation_additional_actions(page, annotation),
        }
        .map_err(|error| at(run, error))?;
    }
    if let Some(effect) = &parsed.border_effect {
        match effect {
            Some(effect) => edit.set_page_annotation_border_effect(page, annotation, effect),
            None => edit.clear_page_annotation_border_effect(page, annotation),
        }
        .map_err(|error| at(run, error))?;
    }
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
        );
    } else {
        println!("wrote {}: annotation properties set", path_text(out));
    }
    Ok(())
}
