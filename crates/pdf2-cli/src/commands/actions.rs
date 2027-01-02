//! `links` and `open-action`: action kind, target and structured fields.

use std::io::Write as _;

use pdf2::{
    Action, ActionDetail, ActionStep, DestinationKind, DestinationViewDetail, OcgStateChange,
};

use super::{Failure, Run, at, display, json, object_text, open, option_json, rect_array};
use crate::term;

fn kind_name(kind: DestinationKind) -> &'static str {
    match kind {
        DestinationKind::Fit => "fit",
        DestinationKind::FitHorizontally => "fitHorizontally",
        DestinationKind::FitVertically => "fitVertically",
        DestinationKind::FitRectangle => "fitRectangle",
        DestinationKind::Xyz => "xyz",
        DestinationKind::Unknown => "unknown",
    }
}

fn page_number(page: Option<usize>) -> String {
    page.map_or_else(|| "null".to_owned(), |index| (index + 1).to_string())
}

/// JSON object for a destination's exact view parameters, or `null`.
pub(crate) fn destination_view_json(view: Option<&DestinationViewDetail>) -> String {
    let Some(view) = view else {
        return "null".to_owned();
    };
    let args: Vec<String> = view.args.iter().map(|arg| json::number(*arg)).collect();
    format!(
        "{{\"form\":{},\"args\":[{}]}}",
        json::string(&view.form),
        args.join(",")
    )
}

fn strings_json(values: &[String]) -> String {
    let items: Vec<String> = values.iter().map(|value| json::string(value)).collect();
    format!("[{}]", items.join(","))
}

pub(crate) fn action_json_fields(action: &Action) -> String {
    match action {
        Action::Uri(uri) => {
            format!("\"action\":\"uri\",\"target\":{}", json::string(uri))
        }
        Action::GoTo(destination) => {
            let page = page_number(destination.page);
            format!(
                "\"action\":\"goto\",\"target\":{page},\"page\":{page},\"kind\":{}",
                json::string(kind_name(destination.kind))
            )
        }
        Action::GoToR {
            file,
            destination,
            new_window,
        } => {
            let named = destination
                .name
                .as_deref()
                .map_or_else(|| "null".to_owned(), json::string);
            format!(
                "\"action\":\"gotor\",\"target\":{file},\"file\":{file},\"page\":{},\"kind\":{},\"name\":{named},\"newWindow\":{new_window}",
                page_number(destination.page),
                json::string(kind_name(destination.kind)),
                file = json::string(file),
            )
        }
        Action::Launch { file } => {
            let file = json::string(file);
            format!("\"action\":\"launch\",\"target\":{file},\"file\":{file}")
        }
        Action::Thread { file, thread } => {
            let file_json = file
                .as_deref()
                .map_or_else(|| "null".to_owned(), json::string);
            let thread_json = thread
                .as_deref()
                .map_or_else(|| "null".to_owned(), json::string);
            format!(
                "\"action\":\"thread\",\"target\":{file_json},\"file\":{file_json},\"thread\":{thread_json}"
            )
        }
        Action::Hide { fields, hidden } => format!(
            "\"action\":\"hide\",\"target\":null,\"fields\":{},\"hidden\":{hidden}",
            strings_json(fields)
        ),
        Action::Named(name) => {
            let name = json::string(name);
            format!("\"action\":\"named\",\"target\":{name},\"name\":{name}")
        }
        Action::Other(name) => {
            format!("\"action\":\"other\",\"target\":{}", json::string(name))
        }
    }
}

fn action_text(action: &Action) -> String {
    match action {
        Action::Uri(uri) => format!("uri {uri}"),
        Action::GoTo(destination) => match destination.page {
            Some(index) => format!("goto page {} ({})", index + 1, kind_name(destination.kind)),
            None => "goto unresolved".to_owned(),
        },
        Action::GoToR {
            file,
            destination,
            new_window,
        } => {
            let mut out = format!("gotor {file} ");
            if let Some(index) = destination.page {
                out.push_str(&format!(
                    "page {} ({})",
                    index + 1,
                    kind_name(destination.kind)
                ));
            } else if let Some(name) = &destination.name {
                out.push_str(&format!("named {name}"));
            } else {
                out.push_str("unresolved");
            }
            if *new_window {
                out.push_str(" new-window");
            }
            out
        }
        Action::Launch { file } => format!("launch {file}"),
        Action::Thread { file, thread } => format!(
            "thread {} {}",
            file.as_deref().unwrap_or("-"),
            thread.as_deref().unwrap_or("-")
        ),
        Action::Hide { fields, hidden } => {
            let verb = if *hidden { "hide" } else { "show" };
            if fields.is_empty() {
                format!("{verb} all")
            } else {
                format!("{verb} {}", fields.join(","))
            }
        }
        Action::Named(name) => format!("named {name}"),
        Action::Other(name) => format!("other {name}"),
    }
}

fn detail_ocg_changes_json(changes: &[OcgStateChange]) -> String {
    let items: Vec<String> = changes
        .iter()
        .map(|change| {
            let (state, id) = match change {
                OcgStateChange::On(id) => ("on", id),
                OcgStateChange::Off(id) => ("off", id),
                OcgStateChange::Toggle(id) => ("toggle", id),
            };
            format!(
                "{{\"state\":{},\"group\":{}}}",
                json::string(state),
                json::string(&format!("{} {}", id.number, id.generation))
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

/// JSON fields for one complete-model action.
pub(crate) fn action_detail_json_fields(action: &ActionDetail) -> String {
    match action {
        ActionDetail::Action(action) => action_json_fields(action),
        ActionDetail::SubmitForm {
            file,
            fields,
            flags,
        } => {
            let file = json::string(file);
            format!(
                "\"action\":\"submitform\",\"target\":{file},\"file\":{file},\"fields\":{},\"flags\":{flags}",
                strings_json(fields)
            )
        }
        ActionDetail::ResetForm { fields, flags } => format!(
            "\"action\":\"resetform\",\"target\":null,\"fields\":{},\"flags\":{flags}",
            strings_json(fields)
        ),
        ActionDetail::ImportData { file } => {
            let file = json::string(file);
            format!("\"action\":\"importdata\",\"target\":{file},\"file\":{file}")
        }
        ActionDetail::SetOcgState {
            changes,
            preserve_radio_buttons,
        } => format!(
            "\"action\":\"setocgstate\",\"target\":null,\"changes\":{},\"preserveRadioButtons\":{preserve_radio_buttons}",
            detail_ocg_changes_json(changes)
        ),
    }
}

/// JSON fields for one action step, including a non-empty `next` array.
pub(crate) fn action_step_json_fields(step: &ActionStep) -> String {
    let base = action_detail_json_fields(&step.action);
    if step.next.is_empty() {
        return base;
    }
    let next: Vec<String> = step
        .next
        .iter()
        .map(|child| format!("{{{}}}", action_step_json_fields(child)))
        .collect();
    format!("{base},\"next\":[{}]", next.join(","))
}

fn action_detail_text(action: &ActionDetail) -> String {
    match action {
        ActionDetail::Action(action) => action_text(action),
        ActionDetail::SubmitForm {
            file,
            fields,
            flags,
        } => format!(
            "submit-form {file} fields [{}] flags {flags}",
            fields.join(",")
        ),
        ActionDetail::ResetForm { fields, flags } => {
            format!("reset-form fields [{}] flags {flags}", fields.join(","))
        }
        ActionDetail::ImportData { file } => format!("import-data {file}"),
        ActionDetail::SetOcgState {
            changes,
            preserve_radio_buttons,
        } => format!(
            "set-ocg-state {} change(s) preserve-rb {preserve_radio_buttons}",
            changes.len()
        ),
    }
}

/// `links`: every link annotation with its rectangle and action target.
pub fn links(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let links = document
        .link_actions_with_next()
        .map_err(|error| at(run, error))?;
    if run.json {
        let mut local = document
            .link_destinations_detail()
            .map_err(|error| at(run, error))?
            .into_iter()
            .map(|(_, detail)| detail.view);
        let mut remote = document
            .link_remote_destinations_detail()
            .map_err(|error| at(run, error))?
            .into_iter()
            .map(|(_, detail)| detail.view);
        let entries: Vec<String> = links
            .iter()
            .map(|(page, link)| {
                let object = match link.id {
                    Some(id) => json::string(&object_text(id)),
                    None => "null".to_owned(),
                };
                let contents = option_json(link.contents.as_deref());
                let view = match &link.action.action {
                    ActionDetail::Action(Action::GoTo(_)) => local.next(),
                    ActionDetail::Action(Action::GoToR { .. }) => remote.next().flatten(),
                    _ => None,
                };
                let view = view.map_or_else(String::new, |view| {
                    format!(",\"view\":{}", destination_view_json(Some(&view)))
                });
                format!(
                    "{{\"page\":{},\"object\":{object},\"rect\":{},{},\"contents\":{contents}{view}}}",
                    page + 1,
                    json::numbers(Some(rect_array(link.rect))),
                    action_step_json_fields(&link.action),
                )
            })
            .collect();
        println!(
            "{{\"file\":{},\"links\":[{}]}}",
            json::string(&display(run)),
            entries.join(",")
        );
    } else {
        let mut out = json::buffer_stdout();
        for (page, link) in &links {
            let object = link.id.map_or_else(|| "-".to_owned(), object_text);
            let target = term::term_safe(&action_detail_text(&link.action.action));
            let contents = link
                .contents
                .as_deref()
                .map(|text| format!(" contents: {}", term::safe(text)))
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "page {}: {target} {object} rect [{}, {}, {}, {}]{contents}",
                page + 1,
                link.rect.x0,
                link.rect.y0,
                link.rect.x1,
                link.rect.y1,
            );
        }
    }
    Ok(())
}

/// `open-action`: the catalog's `/OpenAction`, or absence.
pub fn open_action(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let action = document
        .open_action_with_next()
        .map_err(|error| at(run, error))?;
    if run.json {
        let view = match action.as_ref().map(|step| &step.action) {
            Some(ActionDetail::Action(Action::GoTo(_))) => document
                .open_action_destination_detail()
                .map_err(|error| at(run, error))?
                .map(|detail| detail.view),
            Some(ActionDetail::Action(Action::GoToR { .. })) => document
                .open_action_remote_destination_detail()
                .map_err(|error| at(run, error))?
                .and_then(|detail| detail.view),
            _ => None,
        };
        let view = view.map_or_else(String::new, |view| {
            format!(",\"view\":{}", destination_view_json(Some(&view)))
        });
        let value = action.as_ref().map_or_else(
            || "null".to_owned(),
            |action| format!("{{{}{view}}}", action_step_json_fields(action)),
        );
        println!(
            "{{\"file\":{},\"openAction\":{value}}}",
            json::string(&display(run))
        );
    } else {
        match &action {
            Some(action) => println!("{}", term::safe(&action_detail_text(&action.action))),
            None => println!("none"),
        }
    }
    Ok(())
}
