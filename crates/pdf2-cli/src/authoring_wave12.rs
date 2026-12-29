//! Execution for the wave 12 authoring commands: field `/AA` actions, `/CO`
//! calculation order, widget `/MK` appearance characteristics and the
//! optional content default configuration.

use std::path::Path;

use pdf2::{MutableDocument, ObjectId, OptionalContentDefault};

use crate::args::{Failure, Run};
use crate::authoring_command::AuthoringCommand;
use crate::authoring_edit::{load_json, save_and_write};
use crate::authoring_wave12_json as shapes;
use crate::commands::{at, display, open, path_text};
use crate::json;
use crate::oc_layout_json;

/// Run a wave 12 authoring command, or `None` when `command` is another
/// grouped command handled elsewhere.
pub(crate) fn run(command: &AuthoringCommand) -> Option<Result<(), Failure>> {
    let result = match command {
        AuthoringCommand::SetFieldActions {
            run,
            field,
            actions,
            out,
        } => set_field_actions(run, field, actions, out),
        AuthoringCommand::ClearFieldActions { run, field, out } => {
            clear_field_actions(run, field, out)
        }
        AuthoringCommand::SetFormCalculationOrder { run, fields, out } => {
            set_calculation_order(run, fields, out)
        }
        AuthoringCommand::ClearFormCalculationOrder { run, out } => {
            clear_calculation_order(run, out)
        }
        AuthoringCommand::SetFieldAppearance {
            run,
            field,
            widget,
            appearance,
            out,
        } => set_appearance(run, field, *widget, appearance, out),
        AuthoringCommand::ClearFieldAppearance {
            run,
            field,
            widget,
            out,
        } => clear_appearance(run, field, *widget, out),
        AuthoringCommand::SetOptionalContentDefault {
            run,
            configuration,
            out,
        } => set_optional_content_default(run, configuration, out),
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

fn set_field_actions(
    run: &Run,
    field: &str,
    actions_file: &Path,
    out: &Path,
) -> Result<(), Failure> {
    let actions = load_json(actions_file, shapes::field_actions)?;
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_field_additional_actions_detail(field, &actions)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "field actions set")
}

fn clear_field_actions(run: &Run, field: &str, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.clear_field_additional_actions_detail(field)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "field actions cleared")
}

fn set_calculation_order(run: &Run, fields_file: &Path, out: &Path) -> Result<(), Failure> {
    let names = load_json(fields_file, shapes::calculation_order)?;
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_form_calculation_order(&refs)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "form calculation order set")
}

fn clear_calculation_order(run: &Run, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.clear_form_calculation_order()
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "form calculation order cleared")
}

fn set_appearance(
    run: &Run,
    field: &str,
    widget: usize,
    appearance_file: &Path,
    out: &Path,
) -> Result<(), Failure> {
    let appearance = load_json(appearance_file, shapes::widget_appearance)?;
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_field_widget_appearance(field, widget, &appearance)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "field widget appearance set")
}

fn clear_appearance(run: &Run, field: &str, widget: usize, out: &Path) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(run)?);
    edit.clear_field_widget_appearance(field, widget)
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    written(run, out, "field widget appearance cleared")
}

pub(crate) fn group_id(
    text: &str,
    content: &pdf2::OptionalContent,
    run: &Run,
) -> Result<ObjectId, Failure> {
    if let Some(group) = content
        .groups
        .iter()
        .find(|group| group.name.as_deref() == Some(text))
    {
        return Ok(group.id);
    }
    let mut parts = text.split_whitespace();
    let number = parts
        .next()
        .and_then(|part| part.parse::<u32>().ok())
        .ok_or_else(|| {
            at(
                run,
                pdf2::Error::form(format!("unknown optional content layer `{text}`")),
            )
        })?;
    let generation = match parts.next() {
        Some(part) => part.parse::<u16>().map_err(|_| {
            at(
                run,
                pdf2::Error::form(format!("`{text}` is not a layer name or id")),
            )
        })?,
        None => 0,
    };
    if parts.next().is_some() {
        return Err(at(
            run,
            pdf2::Error::form(format!("`{text}` is not a layer name or id")),
        ));
    }
    Ok(ObjectId::new(number, generation))
}

fn set_optional_content_default(
    run: &Run,
    configuration_file: &Path,
    out: &Path,
) -> Result<(), Failure> {
    let parsed = load_json(configuration_file, shapes::optional_content_config)?;
    let document = open(run)?;
    let content = document
        .optional_content()
        .map_err(|error| at(run, error))?
        .ok_or_else(|| {
            at(
                run,
                pdf2::Error::form("the document declares no optional content groups"),
            )
        })?;
    let mut on = Vec::with_capacity(parsed.on.len());
    for text in &parsed.on {
        on.push(group_id(text, &content, run)?);
    }
    let mut off = Vec::with_capacity(parsed.off.len());
    for text in &parsed.off {
        off.push(group_id(text, &content, run)?);
    }
    let layout =
        oc_layout_json::resolve_layout(&parsed.layout, "optionalContentDefault", |text, _, _| {
            group_id(text, &content, run)
        })?;
    let configuration = OptionalContentDefault {
        base_state: parsed.base_state.unwrap_or(content.base_state),
        on,
        off,
    };
    let mut edit = MutableDocument::new(document);
    edit.set_optional_content_default(&configuration)
        .map_err(|error| at(run, error))?;
    if parsed.layout.present {
        edit.set_optional_content_default_layout(&layout)
            .map_err(|error| at(run, error))?;
    }
    save_and_write(&edit, run, out)?;
    written(run, out, "optional content default set")
}
