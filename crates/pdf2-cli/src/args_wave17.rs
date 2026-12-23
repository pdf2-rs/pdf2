//! Command-line parser for the wave 17 `edit-document-organization` command.

use std::path::PathBuf;

use crate::args::{Command, Failure, Run, value};
use crate::authoring_command::AuthoringCommand;

const NAMES: &[&str] = &["edit-document-organization"];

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

/// Parse the arguments following `edit-document-organization`.
pub(crate) fn parse(name: &str, args: &[String]) -> Result<Command, Failure> {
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
