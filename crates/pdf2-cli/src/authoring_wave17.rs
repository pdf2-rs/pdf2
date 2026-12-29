//! Execution for the wave 17 `edit-document-organization` command.

use std::path::Path;

use pdf2::{MutableDocument, ObjectId, OptionalContentLayout};

use crate::args::{Failure, Run};
use crate::args_wave17::Wave17Command;
use crate::authoring_command::AuthoringCommand;
use crate::authoring_edit::{load_json, save_and_write};
use crate::authoring_wave17_json as shapes;
use crate::commands::{at, display, open, path_text};
use crate::json;

/// Run a wave 17 authoring command, or `None` when `command` is another
/// grouped command handled elsewhere.
pub(crate) fn run(command: &AuthoringCommand) -> Option<Result<(), Failure>> {
    let AuthoringCommand::Wave17(command) = command else {
        return None;
    };
    Some(match command {
        Wave17Command::EditDocumentOrganization { run, spec, out } => {
            edit_organization(run, spec, out)
        }
        Wave17Command::SetOptionalContentGroupUsage {
            run,
            id,
            usage,
            clear,
            out,
        } => set_group_usage(run, *id, usage.as_deref(), *clear, out),
    })
}

fn set_group_usage(
    run: &Run,
    id: ObjectId,
    usage_file: Option<&Path>,
    clear: bool,
    out: &Path,
) -> Result<(), Failure> {
    let usage = if clear {
        None
    } else {
        let path = usage_file.ok_or_else(|| {
            Failure::usage(
                "`set-optional-content-group-usage` needs `--usage <json-file>` or `--clear`",
            )
        })?;
        load_json(path, shapes::usage)?
    };
    let mut edit = MutableDocument::new(open(run)?);
    edit.set_optional_content_group_usage(id, usage.as_ref())
        .map_err(|error| at(run, error))?;
    save_and_write(&edit, run, out)?;
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"id\":{},\"usage\":{}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
            json::string(&format!("{} {}", id.number, id.generation)),
            usage.is_some(),
        );
    } else {
        println!(
            "wrote {}: optional content group {} {} {}",
            path_text(out),
            id.number,
            id.generation,
            if usage.is_some() {
                "usage updated"
            } else {
                "usage cleared"
            },
        );
    }
    Ok(())
}

fn edit_organization(run: &Run, spec_file: &Path, out: &Path) -> Result<(), Failure> {
    let parsed = load_json(spec_file, shapes::organization)?;
    let mut edit = MutableDocument::new(open(run)?);
    if let Some(parts) = &parsed.document_parts {
        match parts {
            Some(parts) => edit
                .set_document_parts(parts)
                .map_err(|error| at(run, error))?,
            None => edit
                .clear_document_parts()
                .map_err(|error| at(run, error))?,
        }
    }
    if let Some(threads) = &parsed.threads {
        match threads {
            Some(threads) => edit
                .set_article_threads(threads)
                .map_err(|error| at(run, error))?,
            None => edit
                .clear_article_threads()
                .map_err(|error| at(run, error))?,
        }
    }
    let mut added_groups = Vec::new();
    if let Some(groups) = &parsed.groups {
        match groups {
            Some(ops) => {
                for spec in &ops.add {
                    let id = edit
                        .add_optional_content_group(spec)
                        .map_err(|error| at(run, error))?;
                    added_groups.push(format!("{} {}", id.number, id.generation));
                }
                for (id, spec) in &ops.update {
                    edit.update_optional_content_group(*id, spec)
                        .map_err(|error| at(run, error))?;
                }
                for id in &ops.remove {
                    edit.remove_optional_content_group(*id)
                        .map_err(|error| at(run, error))?;
                }
            }
            None => {
                let existing = open(run)?
                    .optional_content_groups()
                    .map_err(|error| at(run, error))?;
                for group in existing {
                    edit.remove_optional_content_group(group.id)
                        .map_err(|error| at(run, error))?;
                }
            }
        }
    }
    if let Some(configurations) = &parsed.configurations {
        match configurations {
            Some(spec) => {
                edit.set_optional_content_configurations(
                    &spec.configurations,
                    spec.selected.as_deref(),
                )
                .map_err(|error| at(run, error))?;
                for (configuration, layout) in spec.configurations.iter().zip(&spec.layouts) {
                    if layout != &OptionalContentLayout::default() {
                        edit.set_optional_content_configuration_layout(&configuration.name, layout)
                            .map_err(|error| at(run, error))?;
                    }
                }
            }
            None => edit
                .clear_optional_content_configurations()
                .map_err(|error| at(run, error))?,
        }
    }
    save_and_write(&edit, run, out)?;
    if run.json {
        let added = added_groups
            .iter()
            .map(|id| json::string(id))
            .collect::<Vec<_>>()
            .join(",");
        println!(
            "{{\"file\":{},\"out\":{},\"addedGroups\":[{added}]}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
        );
    } else {
        println!(
            "wrote {}: document organization updated ({} group(s) added)",
            path_text(out),
            added_groups.len()
        );
    }
    Ok(())
}
