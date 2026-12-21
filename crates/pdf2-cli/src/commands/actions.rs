//! `links` and `open-action`: action kind, target and structured fields.

use std::io::Write as _;

use pdf2::{DestinationKind, LinkAction};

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

fn action_json_fields(action: &LinkAction) -> String {
    match action {
        LinkAction::Uri(uri) => {
            format!("\"action\":\"uri\",\"target\":{}", json::string(uri))
        }
        LinkAction::GoTo(destination) => {
            let page = page_number(destination.page);
            format!(
                "\"action\":\"goto\",\"target\":{page},\"page\":{page},\"kind\":{}",
                json::string(kind_name(destination.kind))
            )
        }
        LinkAction::GoToR {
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
        LinkAction::Launch { file } => {
            let file = json::string(file);
            format!("\"action\":\"launch\",\"target\":{file},\"file\":{file}")
        }
        LinkAction::Thread { file, thread } => {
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
        LinkAction::Hide { fields, hidden } => format!(
            "\"action\":\"hide\",\"target\":null,\"fields\":{},\"hidden\":{hidden}",
            strings_json(fields)
        ),
        LinkAction::Named(name) => {
            let name = json::string(name);
            format!("\"action\":\"named\",\"target\":{name},\"name\":{name}")
        }
        LinkAction::Other(name) => {
            format!("\"action\":\"other\",\"target\":{}", json::string(name))
        }
    }
}

fn action_text(action: &LinkAction) -> String {
    match action {
        LinkAction::Uri(uri) => format!("uri {uri}"),
        LinkAction::GoTo(destination) => match destination.page {
            Some(index) => format!("goto page {} ({})", index + 1, kind_name(destination.kind)),
            None => "goto unresolved".to_owned(),
        },
        LinkAction::GoToR {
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
        LinkAction::Launch { file } => format!("launch {file}"),
        LinkAction::Thread { file, thread } => format!(
            "thread {} {}",
            file.as_deref().unwrap_or("-"),
            thread.as_deref().unwrap_or("-")
        ),
        LinkAction::Hide { fields, hidden } => {
            let verb = if *hidden { "hide" } else { "show" };
            if fields.is_empty() {
                format!("{verb} all")
            } else {
                format!("{verb} {}", fields.join(","))
            }
        }
        LinkAction::Named(name) => format!("named {name}"),
        LinkAction::Other(name) => format!("other {name}"),
    }
}

/// `links`: every link annotation with its rectangle and action target.
pub fn links(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let links = document.links().map_err(|error| at(run, error))?;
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
                    action_json_fields(&link.action),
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
            let target = action_text(&link.action);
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
    let action = document.open_action().map_err(|error| at(run, error))?;
    if run.json {
        let value = action.as_ref().map_or_else(
            || "null".to_owned(),
            |action| format!("{{{}}}", action_json_fields(action)),
        );
        println!(
            "{{\"file\":{},\"openAction\":{value}}}",
            json::string(&display(run))
        );
    } else {
        match &action {
            Some(action) => println!("{}", action_text(action)),
            None => println!("none"),
        }
    }
    Ok(())
}
