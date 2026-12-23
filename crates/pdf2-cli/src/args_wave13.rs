//! Command-line parsers for wave 13 form-field authoring commands.

use std::path::PathBuf;

use crate::args::{Command, Failure, Run, value};
use crate::args_annotations::page_value;
use crate::authoring_command::AuthoringCommand;

const NAMES: &[&str] = &[
    "add-text-field",
    "add-checkbox-field",
    "add-choice-field",
    "add-radio-group",
    "remove-form-field",
];

/// Whether `name` is one of the wave 13 form authoring commands.
pub(crate) fn is_command(name: &str) -> bool {
    NAMES.contains(&name)
}

struct Parsed {
    run: Run,
    out: Option<PathBuf>,
    page: Option<usize>,
    spec: Option<PathBuf>,
    positional: Vec<String>,
}

fn parse_options(args: &[String]) -> Result<Parsed, Failure> {
    let mut parsed = Parsed {
        run: Run::default(),
        out: None,
        page: None,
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

fn take_file(parsed: &mut Parsed, command: &str) -> Result<(), Failure> {
    if parsed.positional.is_empty() {
        return Err(Failure::usage(format!("`{command}` needs <file>")));
    }
    parsed.run.file = PathBuf::from(parsed.positional.remove(0));
    Ok(())
}

fn require_out(parsed: &Parsed, command: &str) -> Result<PathBuf, Failure> {
    parsed
        .out
        .clone()
        .ok_or_else(|| Failure::usage(format!("`{command}` needs `--out <path>`")))
}

fn refuse_extra(parsed: &Parsed, command: &str) -> Result<(), Failure> {
    if !parsed.positional.is_empty() {
        return Err(Failure::usage(format!(
            "`{command}` takes only one positional argument"
        )));
    }
    Ok(())
}

fn add_spec(
    parsed: &mut Parsed,
    command: &str,
    out: PathBuf,
) -> Result<(Run, usize, PathBuf, PathBuf), Failure> {
    take_file(parsed, command)?;
    refuse_extra(parsed, command)?;
    let page = parsed
        .page
        .ok_or_else(|| Failure::usage(format!("`{command}` needs `--page <n>`")))?;
    let spec = parsed
        .spec
        .clone()
        .ok_or_else(|| Failure::usage(format!("`{command}` needs `--spec <json-file>`")))?;
    Ok((parsed.run.clone(), page - 1, spec, out))
}

/// Parse the arguments following one of the wave 13 form authoring commands.
pub(crate) fn parse(name: &str, args: &[String]) -> Result<Command, Failure> {
    let mut parsed = parse_options(args)?;
    let out = require_out(&parsed, name)?;
    let command = match name {
        "add-text-field" => {
            let (run, page, spec, out) = add_spec(&mut parsed, name, out)?;
            AuthoringCommand::AddTextField {
                run,
                page,
                spec,
                out,
            }
        }
        "add-checkbox-field" => {
            let (run, page, spec, out) = add_spec(&mut parsed, name, out)?;
            AuthoringCommand::AddCheckboxField {
                run,
                page,
                spec,
                out,
            }
        }
        "add-choice-field" => {
            let (run, page, spec, out) = add_spec(&mut parsed, name, out)?;
            AuthoringCommand::AddChoiceField {
                run,
                page,
                spec,
                out,
            }
        }
        "add-radio-group" => {
            let (run, page, spec, out) = add_spec(&mut parsed, name, out)?;
            AuthoringCommand::AddRadioGroup {
                run,
                page,
                spec,
                out,
            }
        }
        "remove-form-field" => {
            take_file(&mut parsed, name)?;
            if parsed.positional.len() != 1 {
                return Err(Failure::usage(format!("`{name}` needs `<file> <field>`")));
            }
            let field = parsed.positional.remove(0);
            AuthoringCommand::RemoveFormField {
                run: parsed.run,
                field,
                out,
            }
        }
        other => return Err(Failure::usage(format!("unknown command `{other}`"))),
    };
    Ok(Command::Authoring(command))
}
