//! Command-line parsers for wave 21 authoring commands.

use std::path::PathBuf;

use crate::args::{Command, Failure, Run, value};
use crate::args_annotations::page_value;
use crate::authoring_command::AuthoringCommand;

const NAMES: &[&str] = &["add-signature-field", "set-attachment-params"];

/// A parsed wave 21 authoring command.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Wave21Command {
    /// `add-signature-field`: create a signature field widget from JSON.
    AddSignatureField {
        run: Run,
        page: usize,
        spec: PathBuf,
        out: PathBuf,
    },
    /// `set-attachment-params`: write an embedded file's `/Subtype` and `/Params`.
    SetAttachmentParameters {
        run: Run,
        name: String,
        spec: PathBuf,
        out: PathBuf,
    },
}

/// Whether `name` is one of the wave 21 authoring commands.
pub(crate) fn is_command(name: &str) -> bool {
    NAMES.contains(&name)
}

struct Parsed {
    run: Run,
    out: Option<PathBuf>,
    page: Option<usize>,
    name: Option<String>,
    spec: Option<PathBuf>,
    positional: Vec<String>,
}

fn parse_options(args: &[String]) -> Result<Parsed, Failure> {
    let mut parsed = Parsed {
        run: Run::default(),
        out: None,
        page: None,
        name: None,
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
            "--page" | "-n" => {
                parsed.page = Some(page_value(args, index, "--page")?);
                index += 2;
            }
            "--name" => {
                parsed.name = Some(value(args, index)?.to_owned());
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

/// Parse the arguments following one of the wave 21 authoring commands.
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
    let command = match name {
        "add-signature-field" => {
            let page = parsed
                .page
                .ok_or_else(|| Failure::usage(format!("`{name}` needs `--page <n>`")))?;
            AuthoringCommand::Wave21(Wave21Command::AddSignatureField {
                run: parsed.run,
                page: page - 1,
                spec,
                out,
            })
        }
        "set-attachment-params" => {
            let attachment = parsed
                .name
                .clone()
                .ok_or_else(|| Failure::usage(format!("`{name}` needs `--name <name>`")))?;
            AuthoringCommand::Wave21(Wave21Command::SetAttachmentParameters {
                run: parsed.run,
                name: attachment,
                spec,
                out,
            })
        }
        other => return Err(Failure::usage(format!("unknown command `{other}`"))),
    };
    Ok(Command::Authoring(command))
}
