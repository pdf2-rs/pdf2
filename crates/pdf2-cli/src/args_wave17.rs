//! Command-line parser for the wave 17 `edit-document-organization` command.

use std::path::PathBuf;

use pdf2::ObjectId;

use crate::args::{Command, Failure, Run, value};
use crate::authoring_command::AuthoringCommand;

const NAMES: &[&str] = &[
    "edit-document-organization",
    "set-optional-content-group-usage",
];

/// One parsed wave 17 authoring operation.
#[derive(Debug, Clone, PartialEq)]
pub enum Wave17Command {
    /// Apply a JSON document-organization specification to an opened file.
    EditDocumentOrganization {
        /// Shared run options.
        run: Run,
        /// JSON file describing document parts, threads, layers and configs.
        spec: PathBuf,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// Set or clear one optional-content group's `/Usage` dictionary.
    SetOptionalContentGroupUsage {
        /// Shared run options.
        run: Run,
        /// The declared group's object id.
        id: ObjectId,
        /// JSON file holding a usage object, or `null` to clear `/Usage`.
        usage: Option<PathBuf>,
        /// Clear `/Usage` instead of reading `--usage`.
        clear: bool,
        /// Where to write the updated document.
        out: PathBuf,
    },
}

/// Whether `name` is one of the wave 17 authoring commands.
pub(crate) fn is_command(name: &str) -> bool {
    NAMES.contains(&name)
}

struct Parsed {
    run: Run,
    out: Option<PathBuf>,
    spec: Option<PathBuf>,
    positional: Vec<String>,
}

fn parse_options(args: &[String]) -> Result<Parsed, Failure> {
    let mut parsed = Parsed {
        run: Run::default(),
        out: None,
        spec: None,
        positional: Vec::new(),
    };
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--password" | "-p" => {
                parsed.run.password = value(args, index)?.as_bytes().to_vec();
                index += 2;
            }
            "--json" => {
                parsed.run.json = true;
                index += 1;
            }
            "--out" => {
                parsed.out = Some(PathBuf::from(value(args, index)?));
                index += 2;
            }
            "--spec" => {
                parsed.spec = Some(PathBuf::from(value(args, index)?));
                index += 2;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            other => {
                parsed.positional.push(other.to_owned());
                index += 1;
            }
        }
    }
    Ok(parsed)
}

fn parse_id(text: &str) -> Result<ObjectId, Failure> {
    let mut parts = text.split_whitespace();
    let number = parts
        .next()
        .and_then(|part| part.parse::<u32>().ok())
        .ok_or_else(|| Failure::usage("`--id` needs an object id `number generation`"))?;
    let generation = match parts.next() {
        Some(part) => part
            .parse::<u16>()
            .map_err(|_| Failure::usage("`--id` needs an object id `number generation`"))?,
        None => 0,
    };
    if parts.next().is_some() {
        return Err(Failure::usage(
            "`--id` needs an object id `number generation`",
        ));
    }
    Ok(ObjectId::new(number, generation))
}

fn parse_set_usage(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut out = None;
    let mut usage = None;
    let mut id = None;
    let mut clear = false;
    let mut file = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--password" | "-p" => {
                run.password = value(args, index)?.as_bytes().to_vec();
                index += 2;
            }
            "--json" => {
                run.json = true;
                index += 1;
            }
            "--out" => {
                out = Some(PathBuf::from(value(args, index)?));
                index += 2;
            }
            "--id" => {
                id = Some(parse_id(value(args, index)?)?);
                index += 2;
            }
            "--usage" => {
                usage = Some(PathBuf::from(value(args, index)?));
                index += 2;
            }
            "--clear" => {
                clear = true;
                index += 1;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            other => {
                if file.is_some() {
                    return Err(Failure::usage(
                        "`set-optional-content-group-usage` takes only one <file>",
                    ));
                }
                file = Some(PathBuf::from(other));
                index += 1;
            }
        }
    }
    let file =
        file.ok_or_else(|| Failure::usage("`set-optional-content-group-usage` needs <file>"))?;
    let out = out
        .ok_or_else(|| Failure::usage("`set-optional-content-group-usage` needs `--out <path>`"))?;
    let id =
        id.ok_or_else(|| Failure::usage("`set-optional-content-group-usage` needs `--id <id>`"))?;
    match (&usage, clear) {
        (Some(_), true) => {
            return Err(Failure::usage(
                "`set-optional-content-group-usage` takes `--usage` or `--clear`, not both",
            ));
        }
        (None, false) => {
            return Err(Failure::usage(
                "`set-optional-content-group-usage` needs `--usage <json-file>` or `--clear`",
            ));
        }
        _ => {}
    }
    run.file = file;
    Ok(Command::Authoring(AuthoringCommand::Wave17(
        Wave17Command::SetOptionalContentGroupUsage {
            run,
            id,
            usage,
            clear,
            out,
        },
    )))
}

/// Parse the arguments following `edit-document-organization`.
pub(crate) fn parse(name: &str, args: &[String]) -> Result<Command, Failure> {
    if name == "set-optional-content-group-usage" {
        return parse_set_usage(args);
    }
    let mut parsed = parse_options(args)?;
    if parsed.positional.is_empty() {
        return Err(Failure::usage(format!("`{name}` needs <file>")));
    }
    if parsed.positional.len() != 1 {
        return Err(Failure::usage(format!(
            "`{name}` takes only one positional argument"
        )));
    }
    parsed.run.file = PathBuf::from(parsed.positional.remove(0));
    let out = parsed
        .out
        .clone()
        .ok_or_else(|| Failure::usage(format!("`{name}` needs `--out <path>`")))?;
    let spec = parsed
        .spec
        .clone()
        .ok_or_else(|| Failure::usage(format!("`{name}` needs `--spec <json-file>`")))?;
    Ok(Command::Authoring(AuthoringCommand::Wave17(
        Wave17Command::EditDocumentOrganization {
            run: parsed.run,
            spec,
            out,
        },
    )))
}
