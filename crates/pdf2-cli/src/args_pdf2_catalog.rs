//! Command-line parsers for catalog `/Extensions` and `/OutputIntents`
//! authoring.

use std::path::PathBuf;

use crate::args::{Command, Failure, Run, value};
use crate::authoring_command::AuthoringCommand;

const NAMES: &[&str] = &[
    "set-extensions",
    "clear-extensions",
    "set-output-intents",
    "clear-output-intents",
];

/// Whether `name` is one of the catalog extension/intent commands.
pub(crate) fn is_command(name: &str) -> bool {
    NAMES.contains(&name)
}

/// Parse the arguments following one of these commands.
pub(crate) fn parse(name: &str, args: &[String]) -> Result<Command, Failure> {
    let command = match name {
        "set-extensions" => parse_set(args, "set-extensions", "--extensions", true)?,
        "clear-extensions" => parse_set(args, "clear-extensions", "", false)?,
        "set-output-intents" => parse_set(args, "set-output-intents", "--intents", true)?,
        "clear-output-intents" => parse_set(args, "clear-output-intents", "", false)?,
        other => return Err(Failure::usage(format!("unknown command `{other}`"))),
    };
    Ok(Command::Authoring(command))
}

fn parse_set(
    args: &[String],
    command: &str,
    option: &str,
    wants_input: bool,
) -> Result<AuthoringCommand, Failure> {
    let mut run = Run::default();
    let mut file = None;
    let mut out = None;
    let mut input = None;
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
            name if wants_input && name == option => {
                input = Some(PathBuf::from(value(args, at)?));
                at += 2;
            }
            other if other.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{other}`")));
            }
            other => {
                if file.is_some() {
                    return Err(Failure::usage("only one file may be given"));
                }
                file = Some(PathBuf::from(other));
                at += 1;
            }
        }
    }
    let file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    let out = out.ok_or_else(|| Failure::usage(format!("`{command}` needs `--out <path>`")))?;
    let run = Run { file, ..run };
    if !wants_input {
        return Ok(match command {
            "clear-extensions" => AuthoringCommand::ClearExtensions { run, out },
            _ => AuthoringCommand::ClearOutputIntents { run, out },
        });
    }
    let input =
        input.ok_or_else(|| Failure::usage(format!("`{command}` needs `{option} <json-file>`")))?;
    Ok(match command {
        "set-extensions" => AuthoringCommand::SetExtensions {
            run,
            extensions: input,
            out,
        },
        _ => AuthoringCommand::SetOutputIntents {
            run,
            intents: input,
            out,
        },
    })
}
