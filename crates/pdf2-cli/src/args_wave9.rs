//! CLI commands for form metadata, transition effects, page groups, additional
//! actions and collection dictionaries.

use std::path::PathBuf;

use pdf2::{MutableDocument, PageGroup};

use crate::args::{Command, Failure, Run, value};
mod format;

use crate::authoring_edit::save_and_write;
use crate::commands::{at, display, open};
use crate::json;
use crate::term;
use format::*;

const NAMES: &[&str] = &[
    "additional-actions",
    "collection",
    "page-group",
    "set-page-group",
    "clear-page-group",
    "set-transition-effect",
    "set-field-metadata",
];

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Extra9 {
    AdditionalActions {
        run: Run,
        page: Option<usize>,
    },
    Collection(Run),
    PageGroup {
        run: Run,
        page: usize,
    },
    SetPageGroup {
        run: Run,
        page: usize,
        group: PageGroup,
        out: PathBuf,
    },
    ClearPageGroup {
        run: Run,
        page: usize,
        out: PathBuf,
    },
    SetTransitionEffect {
        run: Run,
        page: usize,
        dimension: Option<String>,
        motion: Option<String>,
        direction: Option<i64>,
        out: PathBuf,
    },
    SetFieldMetadata {
        run: Run,
        field: String,
        tooltip: Option<Option<String>>,
        mapping_name: Option<Option<String>>,
        rich_text: Option<Option<String>>,
        default_style: Option<Option<String>>,
        top_index: Option<Option<i64>>,
        out: PathBuf,
    },
}

pub(crate) fn is_command(name: &str) -> bool {
    NAMES.contains(&name)
}

fn set_or_clear(
    flag: &str,
    args: &[String],
    at: &mut usize,
) -> Result<Option<Option<String>>, Failure> {
    match flag {
        "--clear-tooltip"
        | "--clear-mapping-name"
        | "--clear-rich-text"
        | "--clear-default-style" => {
            *at += 1;
            Ok(Some(None))
        }
        _ => {
            let text = value(args, *at)?.to_owned();
            *at += 2;
            Ok(Some(Some(text)))
        }
    }
}

pub(crate) fn parse(name: &str, args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut out: Option<PathBuf> = None;
    let mut page: Option<usize> = None;
    let mut dimension = None;
    let mut motion = None;
    let mut direction: Option<i64> = None;
    let mut color_space: Option<String> = None;
    let mut isolated = false;
    let mut knockout = false;
    let mut tooltip: Option<Option<String>> = None;
    let mut mapping_name: Option<Option<String>> = None;
    let mut rich_text: Option<Option<String>> = None;
    let mut default_style: Option<Option<String>> = None;
    let mut top_index: Option<Option<i64>> = None;
    let mut files: Vec<String> = Vec::new();
    let mut at = 0;
    while at < args.len() {
        match args[at].as_str() {
            "--password" | "-p" => {
                run.password = value(args, at)?.as_bytes().to_vec();
                at += 2;
            }
            "--json" => {
                run.json = true;
                at += 1;
            }
            "--out" => {
                out = Some(PathBuf::from(value(args, at)?));
                at += 2;
            }
            "--page" | "-n" => {
                let text = value(args, at)?;
                let number: usize = text.parse().map_err(|_| {
                    Failure::usage(format!("`--page` needs a number, got `{text}`"))
                })?;
                if number == 0 {
                    return Err(Failure::usage("`--page` counts from 1"));
                }
                page = Some(number - 1);
                at += 2;
            }
            "--dimension" => {
                dimension = Some(value(args, at)?.to_owned());
                at += 2;
            }
            "--motion" => {
                motion = Some(value(args, at)?.to_owned());
                at += 2;
            }
            "--direction" => {
                let text = value(args, at)?;
                direction = Some(
                    text.parse()
                        .map_err(|_| Failure::usage(format!("bad direction `{text}`")))?,
                );
                at += 2;
            }
            "--color-space" => {
                color_space = Some(value(args, at)?.to_owned());
                at += 2;
            }
            "--isolated" => {
                isolated = true;
                at += 1;
            }
            "--knockout" => {
                knockout = true;
                at += 1;
            }
            "--tooltip" | "--clear-tooltip" => {
                tooltip = set_or_clear(args[at].as_str(), args, &mut at)?;
            }
            "--mapping-name" | "--clear-mapping-name" => {
                mapping_name = set_or_clear(args[at].as_str(), args, &mut at)?;
            }
            "--rich-text" | "--clear-rich-text" => {
                rich_text = set_or_clear(args[at].as_str(), args, &mut at)?;
            }
            "--default-style" | "--clear-default-style" => {
                default_style = set_or_clear(args[at].as_str(), args, &mut at)?;
            }
            "--top-index" => {
                let text = value(args, at)?;
                let parsed = text
                    .parse()
                    .map_err(|_| Failure::usage(format!("bad top index `{text}`")))?;
                top_index = Some(Some(parsed));
                at += 2;
            }
            "--clear-top-index" => {
                top_index = Some(None);
                at += 1;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                files.push(value.to_owned());
                at += 1;
            }
        }
    }
    let file = files
        .first()
        .cloned()
        .ok_or_else(|| Failure::usage("missing <file>"))?;
    run.file = PathBuf::from(file);
    let needs_page = |page: Option<usize>| {
        page.ok_or_else(|| Failure::usage(format!("`{name}` needs `--page <n>`")))
    };
    let needs_out = || {
        out.clone()
            .ok_or_else(|| Failure::usage(format!("`{name}` needs `--out <path>`")))
    };
    let extra = match name {
        "additional-actions" => Extra9::AdditionalActions { run, page },
        "collection" => Extra9::Collection(run),
        "page-group" => Extra9::PageGroup {
            run,
            page: needs_page(page)?,
        },
        "set-page-group" => Extra9::SetPageGroup {
            run,
            page: needs_page(page)?,
            group: PageGroup {
                color_space,
                isolated,
                knockout,
            },
            out: needs_out()?,
        },
        "clear-page-group" => Extra9::ClearPageGroup {
            run,
            page: needs_page(page)?,
            out: needs_out()?,
        },
        "set-transition-effect" => Extra9::SetTransitionEffect {
            run,
            page: needs_page(page)?,
            dimension,
            motion,
            direction,
            out: needs_out()?,
        },
        "set-field-metadata" => {
            let field = files
                .get(1)
                .cloned()
                .ok_or_else(|| Failure::usage("`set-field-metadata` needs `<file> <field>`"))?;
            Extra9::SetFieldMetadata {
                run,
                field,
                tooltip,
                mapping_name,
                rich_text,
                default_style,
                top_index,
                out: needs_out()?,
            }
        }
        other => return Err(Failure::usage(format!("unknown command `{other}`"))),
    };
    Ok(Command::Extra9(extra))
}

pub(crate) fn run(extra: &Extra9) -> Result<(), Failure> {
    match extra {
        Extra9::AdditionalActions { run, page } => {
            let document = open(run)?;
            if let Some(page) = page {
                let aa = document
                    .page_additional_actions(*page)
                    .map_err(|error| at(run, error))?;
                let value = aa
                    .as_ref()
                    .map_or_else(|| "null".to_owned(), page_actions_json);
                if run.json {
                    println!(
                        "{{\"file\":{},\"page\":{},\"additionalActions\":{value}}}",
                        json::string(&display(run)),
                        page + 1
                    );
                } else if let Some(aa) = aa {
                    for (label, action) in [("open", &aa.open), ("close", &aa.close)] {
                        if let Some(action) = action {
                            println!("{label}: {}", term::safe(&action_text(action)));
                        }
                    }
                } else {
                    println!("none");
                }
            } else {
                let aa = document
                    .catalog_additional_actions()
                    .map_err(|error| at(run, error))?;
                let value = aa
                    .as_ref()
                    .map_or_else(|| "null".to_owned(), catalog_actions_json);
                if run.json {
                    println!(
                        "{{\"file\":{},\"additionalActions\":{value}}}",
                        json::string(&display(run))
                    );
                } else if let Some(aa) = aa {
                    for (label, action) in [
                        ("will close", &aa.will_close),
                        ("will save", &aa.will_save),
                        ("did save", &aa.did_save),
                        ("will print", &aa.will_print),
                        ("did print", &aa.did_print),
                    ] {
                        if let Some(action) = action {
                            println!("{label}: {}", term::safe(&action_text(action)));
                        }
                    }
                } else {
                    println!("none");
                }
            }
            Ok(())
        }
        Extra9::Collection(run) => {
            let document = open(run)?;
            let collection = document.collection().map_err(|error| at(run, error))?;
            if run.json {
                let value = collection
                    .as_ref()
                    .map_or_else(|| "null".to_owned(), collection_json);
                println!(
                    "{{\"file\":{},\"collection\":{value}}}",
                    json::string(&display(run))
                );
            } else if let Some(collection) = collection {
                println!(
                    "view: {}",
                    term::safe(collection.view.as_deref().unwrap_or("-"))
                );
                if let Some(sort) = collection.sort {
                    println!(
                        "sort: {} ({})",
                        term::safe(&sort.key),
                        if sort.ascending {
                            "ascending"
                        } else {
                            "descending"
                        }
                    );
                }
                for field in collection.fields {
                    println!(
                        "field {}: subtype {} order {} read-only {} hidden {} editable {}",
                        term::safe(&field.name),
                        term::safe(&field.subtype),
                        field
                            .order
                            .map_or_else(|| "-".to_owned(), |order| order.to_string()),
                        field.read_only,
                        field.hidden,
                        field.editable,
                    );
                }
            } else {
                println!("none");
            }
            Ok(())
        }
        Extra9::PageGroup { run, page } => {
            let document = open(run)?;
            let group = document.page_group(*page).map_err(|error| at(run, error))?;
            if run.json {
                let value = group.as_ref().map_or_else(
                    || "null".to_owned(),
                    |group| {
                        format!(
                            "{{\"colorSpace\":{},\"isolated\":{},\"knockout\":{}}}",
                            group
                                .color_space
                                .as_deref()
                                .map_or_else(|| "null".to_owned(), json::string),
                            group.isolated,
                            group.knockout
                        )
                    },
                );
                println!(
                    "{{\"file\":{},\"page\":{},\"group\":{value}}}",
                    json::string(&display(run)),
                    page + 1
                );
            } else if let Some(group) = group {
                println!(
                    "color space: {}",
                    term::safe(group.color_space.as_deref().unwrap_or("-"))
                );
                println!("isolated: {}", group.isolated);
                println!("knockout: {}", group.knockout);
            } else {
                println!("none");
            }
            Ok(())
        }
        Extra9::SetPageGroup {
            run,
            page,
            group,
            out,
        } => {
            let mut edit = MutableDocument::new(open(run)?);
            edit.set_page_group(*page, group)
                .map_err(|error| at(run, error))?;
            save_and_write(&edit, run, out)?;
            written(run, out, "page group set")
        }
        Extra9::ClearPageGroup { run, page, out } => {
            let mut edit = MutableDocument::new(open(run)?);
            edit.clear_page_group(*page)
                .map_err(|error| at(run, error))?;
            save_and_write(&edit, run, out)?;
            written(run, out, "page group cleared")
        }
        Extra9::SetTransitionEffect {
            run,
            page,
            dimension,
            motion,
            direction,
            out,
        } => {
            let mut edit = MutableDocument::new(open(run)?);
            edit.set_page_transition_effect(
                *page,
                dimension.as_deref(),
                motion.as_deref(),
                *direction,
            )
            .map_err(|error| at(run, error))?;
            save_and_write(&edit, run, out)?;
            written(run, out, "transition effect set")
        }
        Extra9::SetFieldMetadata {
            run,
            field,
            tooltip,
            mapping_name,
            rich_text,
            default_style,
            top_index,
            out,
        } => {
            let mut edit = MutableDocument::new(open(run)?);
            if let Some(value) = tooltip {
                edit.set_field_tooltip(field, value.as_deref())
                    .map_err(|error| at(run, error))?;
            }
            if let Some(value) = mapping_name {
                edit.set_field_mapping_name(field, value.as_deref())
                    .map_err(|error| at(run, error))?;
            }
            if let Some(value) = rich_text {
                edit.set_field_rich_text(field, value.as_deref())
                    .map_err(|error| at(run, error))?;
            }
            if let Some(value) = default_style {
                edit.set_field_default_style(field, value.as_deref())
                    .map_err(|error| at(run, error))?;
            }
            if let Some(value) = top_index {
                edit.set_choice_top_index(field, *value)
                    .map_err(|error| at(run, error))?;
            }
            save_and_write(&edit, run, out)?;
            written(run, out, "field metadata set")
        }
    }
}
