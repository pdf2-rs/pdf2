//! `links` and `open-action`: action kind, target and structured fields.

use std::io::Write as _;

use pdf2::{
    Action, ActionDetail, DestinationKind, GoToERelationship, GoToETarget, GoToETargetAnnotation,
    GoToETargetPage, OcgStateChange,
};

use super::{Failure, Run, at, display, json, object_text, open, option_json, rect_array};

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

fn goto_e_target_json(target: &GoToETarget) -> String {
    let (page, page_name) = match &target.page {
        Some(GoToETargetPage::Page(index)) => ((index + 1).to_string(), "null".to_owned()),
        Some(GoToETargetPage::Named(name)) => ("null".to_owned(), json::string(name)),
        None => ("null".to_owned(), "null".to_owned()),
    };
    let (annotation, annotation_name) = match &target.annotation {
        Some(GoToETargetAnnotation::Index(index)) => ((index + 1).to_string(), "null".to_owned()),
        Some(GoToETargetAnnotation::Name(name)) => ("null".to_owned(), json::string(name)),
        None => ("null".to_owned(), "null".to_owned()),
    };
    let relationship = match target.relationship {
        GoToERelationship::Parent => "parent",
        GoToERelationship::Child => "child",
    };
    let name = target
        .name
        .as_deref()
        .map_or_else(|| "null".to_owned(), json::string);
    let nested = target
        .target
        .as_ref()
        .map_or_else(|| "null".to_owned(), |target| goto_e_target_json(target));
    format!(
        "{{\"relationship\":{},\"name\":{name},\"page\":{page},\"pageName\":{page_name},\"annotation\":{annotation},\"annotationName\":{annotation_name},\"target\":{nested}}}",
        json::string(relationship)
    )
}

fn goto_e_target_text(target: &GoToETarget) -> String {
    let mut out = match target.relationship {
        GoToERelationship::Parent => "parent".to_owned(),
        GoToERelationship::Child => match (&target.name, &target.page, &target.annotation) {
            (Some(name), _, _) => format!("child {name}"),
            (_, Some(GoToETargetPage::Page(page)), Some(GoToETargetAnnotation::Index(index))) => {
                format!("child page {} annotation {}", page + 1, index + 1)
            }
            (_, Some(GoToETargetPage::Page(page)), Some(GoToETargetAnnotation::Name(name))) => {
                format!("child page {} annotation {name}", page + 1)
            }
            (_, Some(GoToETargetPage::Named(dest)), Some(GoToETargetAnnotation::Index(index))) => {
                format!("child dest {dest} annotation {}", index + 1)
            }
            (_, Some(GoToETargetPage::Named(dest)), Some(GoToETargetAnnotation::Name(name))) => {
                format!("child dest {dest} annotation {name}")
            }
            _ => "child".to_owned(),
        },
    };
    if let Some(nested) = &target.target {
        out.push_str(" -> ");
        out.push_str(&goto_e_target_text(nested));
    }
    out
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
        ActionDetail::GoToE {
            file,
            destination,
            new_window,
            target,
        } => {
            let file = json::string(file);
            let named = destination
                .name
                .as_deref()
                .map_or_else(|| "null".to_owned(), json::string);
            let target = target
                .as_ref()
                .map_or_else(|| "null".to_owned(), goto_e_target_json);
            format!(
                "\"action\":\"gotoe\",\"target\":{file},\"file\":{file},\"page\":{},\"kind\":{},\"name\":{named},\"newWindow\":{new_window},\"targetChain\":{target}",
                page_number(destination.page),
                json::string(kind_name(destination.kind)),
            )
        }
        ActionDetail::GoToDp { part } => {
            let id = json::string(&format!("{} {}", part.number, part.generation));
            format!("\"action\":\"gotodp\",\"target\":{id},\"part\":{id}")
        }
    }
}

pub(crate) fn action_detail_text(action: &ActionDetail) -> String {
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
        ActionDetail::GoToE {
            file,
            destination,
            new_window,
            target,
        } => {
            let mut out = format!("gotoe {file} ");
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
            if let Some(target) = target {
                out.push_str(" target ");
                out.push_str(&goto_e_target_text(target));
            }
            out
        }
        ActionDetail::GoToDp { part } => {
            format!("gotodp {} {}", part.number, part.generation)
        }
    }
}

/// `links`: every link annotation with its rectangle and action target.
pub fn links(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let links = document
        .link_actions_detail()
        .map_err(|error| at(run, error))?;
    if run.json {
        let entries: Vec<String> = links
            .iter()
            .map(|(page, link)| {
                let object = match link.id {
                    Some(id) => json::string(&object_text(id)),
                    None => "null".to_owned(),
                };
                let contents = option_json(link.contents.as_deref());
                format!(
                    "{{\"page\":{},\"object\":{object},\"rect\":{},{},\"contents\":{contents}}}",
                    page + 1,
                    json::numbers(Some(rect_array(link.rect))),
                    action_detail_json_fields(&link.action),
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
            let target = action_detail_text(&link.action);
            let contents = link
                .contents
                .as_deref()
                .map(|text| format!(" contents: {text}"))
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
        .open_action_full_detail()
        .map_err(|error| at(run, error))?;
    if run.json {
        let value = action.as_ref().map_or_else(
            || "null".to_owned(),
            |action| format!("{{{}}}", action_detail_json_fields(action)),
        );
        println!(
            "{{\"file\":{},\"openAction\":{value}}}",
            json::string(&display(run))
        );
    } else {
        match &action {
            Some(action) => println!("{}", action_detail_text(action)),
            None => println!("none"),
        }
    }
    Ok(())
}
