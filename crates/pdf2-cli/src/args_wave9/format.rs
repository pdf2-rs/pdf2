//! Formatting helpers for the wave9 CLI read commands.

use pdf2::{
    Action, ActionDetail, CatalogAdditionalActionsDetail, Collection, DestinationKind,
    PageAdditionalActionsDetail,
};

use crate::args::{Failure, Run};
use crate::commands::{display, path_text};
use crate::json;

pub(super) fn kind_name(kind: DestinationKind) -> &'static str {
    match kind {
        DestinationKind::Fit => "fit",
        DestinationKind::FitHorizontally => "fitHorizontally",
        DestinationKind::FitVertically => "fitVertically",
        DestinationKind::FitRectangle => "fitRectangle",
        DestinationKind::Xyz => "xyz",
        DestinationKind::Unknown => "unknown",
    }
}

fn action_detail_json(action: &ActionDetail) -> String {
    format!("{{{}}}", crate::commands::action_detail_json_fields(action))
}

fn option_action_detail_json(action: Option<&ActionDetail>) -> String {
    action.map_or_else(|| "null".to_owned(), action_detail_json)
}

pub(super) fn action_detail_text(action: &ActionDetail) -> String {
    match action {
        ActionDetail::Action(action) => action_text(action),
        other => crate::commands::action_detail_text(other),
    }
}

pub(super) fn action_text(action: &Action) -> String {
    match action {
        Action::Uri(uri) => format!("uri {uri}"),
        Action::GoTo(destination) => match destination.page {
            Some(page) => format!("goto page {} ({})", page + 1, kind_name(destination.kind)),
            None => "goto unresolved".to_owned(),
        },
        Action::GoToR { file, .. } => format!("gotor {file}"),
        Action::Launch { file } => format!("launch {file}"),
        Action::Thread { file, thread } => format!(
            "thread {} {}",
            file.as_deref().unwrap_or("-"),
            thread.as_deref().unwrap_or("-")
        ),
        Action::Hide { fields, hidden } => {
            format!(
                "hide [{}] {}",
                fields.join(","),
                if *hidden { "hidden" } else { "shown" }
            )
        }
        Action::Named(name) => format!("named {name}"),
        Action::Other(name) => format!("other ({name})"),
    }
}

pub(super) fn written(run: &Run, out: &std::path::Path, action: &str) -> Result<(), Failure> {
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out))
        );
    } else {
        println!("wrote {}: {action}", path_text(out));
    }
    Ok(())
}

pub(super) fn catalog_actions_json(aa: &CatalogAdditionalActionsDetail) -> String {
    format!(
        "{{\"willClose\":{},\"willSave\":{},\"didSave\":{},\"willPrint\":{},\"didPrint\":{}}}",
        option_action_detail_json(aa.will_close.as_ref()),
        option_action_detail_json(aa.will_save.as_ref()),
        option_action_detail_json(aa.did_save.as_ref()),
        option_action_detail_json(aa.will_print.as_ref()),
        option_action_detail_json(aa.did_print.as_ref()),
    )
}

pub(super) fn page_actions_json(aa: &PageAdditionalActionsDetail) -> String {
    format!(
        "{{\"open\":{},\"close\":{}}}",
        option_action_detail_json(aa.open.as_ref()),
        option_action_detail_json(aa.close.as_ref()),
    )
}

pub(super) fn collection_json(collection: &Collection) -> String {
    let sort = match &collection.sort {
        Some(sort) => format!(
            "{{\"key\":{},\"ascending\":{}}}",
            json::string(&sort.key),
            sort.ascending
        ),
        None => "null".to_owned(),
    };
    let fields = collection
        .fields
        .iter()
        .map(|field| {
            format!(
                "{{\"name\":{},\"subtype\":{},\"order\":{},\"readOnly\":{},\"hidden\":{},\"editable\":{}}}",
                json::string(&field.name),
                json::string(&field.subtype),
                field.order.map_or_else(|| "null".to_owned(), |order| order.to_string()),
                field.read_only,
                field.hidden,
                field.editable,
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{{\"view\":{},\"sort\":{sort},\"fields\":[{fields}]}}",
        collection
            .view
            .as_deref()
            .map_or_else(|| "null".to_owned(), json::string),
    )
}
