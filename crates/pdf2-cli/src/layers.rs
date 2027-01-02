//! `layers`: optional-content groups and their `/Usage` dictionaries.

use std::io::Write;

use pdf2::{ObjectId, OptionalContentCreatorInfo, OptionalContentUsage, OptionalContentUsageState};

use crate::args::{Failure, Run};
use crate::commands::{at, display, open, option_json};
use crate::json;
use crate::term;

fn id_text(id: ObjectId) -> String {
    format!("{} {}", id.number, id.generation)
}

fn state_name(state: OptionalContentUsageState) -> &'static str {
    match state {
        OptionalContentUsageState::On => "ON",
        OptionalContentUsageState::Off => "OFF",
    }
}

fn creator_info_json(info: &OptionalContentCreatorInfo) -> String {
    format!(
        "{{\"creator\":{},\"producer\":{},\"creationDate\":{}}}",
        json::string(&info.creator),
        option_json(info.producer.as_deref()),
        option_json(info.creation_date.as_deref()),
    )
}

fn usage_json(usage: Option<&OptionalContentUsage>) -> String {
    let Some(usage) = usage else {
        return "null".to_owned();
    };
    let creator_info = usage
        .creator_info
        .as_ref()
        .map_or_else(|| "null".to_owned(), creator_info_json);
    format!(
        "{{\"viewState\":{},\"printState\":{},\"exportState\":{},\"creatorInfo\":{creator_info},\"language\":{},\"pageElement\":{}}}",
        json::string(state_name(usage.view_state)),
        json::string(state_name(usage.print_state)),
        json::string(state_name(usage.export_state)),
        option_json(usage.language.as_deref()),
        option_json(usage.page_element.as_deref()),
    )
}

/// Print optional-content groups with names, intents, default visibility and
/// `/Usage` dictionaries.
pub(crate) fn layers(run: &Run) -> Result<(), Failure> {
    let document = open(run)?;
    let content = document
        .optional_content()
        .map_err(|error| at(run, error))?;
    let groups = content
        .as_ref()
        .map_or(&[][..], |content| content.groups.as_slice());
    let mut usages = Vec::with_capacity(groups.len());
    for group in groups {
        usages.push(
            document
                .optional_content_group_usage(group.id)
                .map_err(|error| at(run, error))?,
        );
    }
    if run.json {
        let items: Vec<String> = groups
            .iter()
            .zip(usages.iter())
            .map(|(group, usage)| {
                let intent = group
                    .intent
                    .iter()
                    .map(|name| json::string(name))
                    .collect::<Vec<_>>()
                    .join(",");
                format!(
                    "{{\"id\":{},\"objectNumber\":{},\"name\":{},\"intent\":[{intent}],\"visibleByDefault\":{},\"usage\":{}}}",
                    json::string(&id_text(group.id)),
                    group.id.number,
                    option_json(group.name.as_deref()),
                    group.visible_by_default,
                    usage_json(usage.as_ref()),
                )
            })
            .collect();
        println!(
            "{{\"file\":{},\"layers\":[{}]}}",
            json::string(&display(run)),
            items.join(",")
        );
    } else {
        let mut out = json::buffer_stdout();
        for (group, usage) in groups.iter().zip(usages.iter()) {
            let name = term::term_safe(group.name.as_deref().unwrap_or("(unnamed)"));
            let intent = term::term_safe(&group.intent.join(", "));
            let visibility = if group.visible_by_default {
                "visible"
            } else {
                "hidden"
            };
            let _ = writeln!(
                out,
                "layer {}: {name} [{intent}] {visibility}",
                id_text(group.id)
            );
            if let Some(usage) = usage {
                let _ = writeln!(
                    out,
                    "  usage: view={} print={} export={}",
                    state_name(usage.view_state),
                    state_name(usage.print_state),
                    state_name(usage.export_state),
                );
                if let Some(info) = &usage.creator_info {
                    let _ = write!(out, "  creatorInfo: creator={}", term::safe(&info.creator));
                    if let Some(producer) = &info.producer {
                        let _ = write!(out, " producer={}", term::safe(producer));
                    }
                    if let Some(date) = &info.creation_date {
                        let _ = write!(out, " creationDate={}", term::safe(date));
                    }
                    let _ = writeln!(out);
                }
                if let Some(language) = &usage.language {
                    let _ = writeln!(out, "  language: {}", term::safe(language));
                }
                if let Some(page_element) = &usage.page_element {
                    let _ = writeln!(out, "  pageElement: {}", term::safe(page_element));
                }
            }
        }
    }
    Ok(())
}
