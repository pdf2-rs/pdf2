//! Command-line parsers for wave 11 authoring: additional actions,
//! collections, annotation replies and choice-field options.

use std::path::PathBuf;

use crate::args::{Command, Failure, Run, value};
use crate::args_annotations::page_value;
use crate::authoring_command::AuthoringCommand;

const NAMES: &[&str] = &[
    "set-additional-actions",
    "clear-additional-actions",
    "set-collection",
    "clear-collection",
    "set-annotation-reply",
    "clear-annotation-reply",
    "set-field-options",
    "clear-field-options",
];

/// Whether `name` is one of the wave 11 authoring commands.
pub(crate) fn is_command(name: &str) -> bool {
    NAMES.contains(&name)
}

struct Parsed {
    run: Run,
    out: Option<PathBuf>,
    page: Option<usize>,
    annotation: Option<usize>,
    target: Option<usize>,
    kind: Option<String>,
    json_file: Option<PathBuf>,
    positional: Vec<String>,
}

fn positive(text: &str, option: &str) -> Result<usize, Failure> {
    let number: usize = text
        .parse()
        .map_err(|_| Failure::usage(format!("`{option}` needs a number, got `{text}`")))?;
    if number == 0 {
        return Err(Failure::usage(format!("`{option}` counts from 1")));
    }
    Ok(number)
}

fn parse_options(args: &[String]) -> Result<Parsed, Failure> {
    let mut parsed = Parsed {
        run: Run::default(),
        out: None,
        page: None,
        annotation: None,
        target: None,
        kind: None,
        json_file: None,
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
            "--annotation" => {
                parsed.annotation = Some(positive(value(args, index)?, "--annotation")?);
                index += 2;
            }
            "--target" => {
                parsed.target = Some(positive(value(args, index)?, "--target")?);
                index += 2;
            }
            "--type" => {
                parsed.kind = Some(value(args, index)?.to_owned());
                index += 2;
            }
            "--actions" | "--collection" | "--options" => {
                parsed.json_file = Some(PathBuf::from(value(args, index)?));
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

fn take_file(parsed: &mut Parsed, command: &str) -> Result<PathBuf, Failure> {
    if parsed.positional.is_empty() {
        return Err(Failure::usage(format!("`{command}` needs <file>")));
    }
    parsed.run.file = PathBuf::from(parsed.positional.remove(0));
    Ok(parsed.run.file.clone())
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

/// Parse the arguments following one of the wave 11 authoring commands.
pub(crate) fn parse(name: &str, args: &[String]) -> Result<Command, Failure> {
    let mut parsed = parse_options(args)?;
    let out = require_out(&parsed, name)?;
    let command = match name {
        "set-additional-actions" => {
            take_file(&mut parsed, name)?;
            refuse_extra(&parsed, name)?;
            let actions = parsed
                .json_file
                .ok_or_else(|| Failure::usage(format!("`{name}` needs `--actions <json-file>`")))?;
            AuthoringCommand::SetAdditionalActions {
                run: parsed.run,
                page: parsed.page.map(|page| page - 1),
                actions,
                out,
            }
        }
        "clear-additional-actions" => {
            take_file(&mut parsed, name)?;
            refuse_extra(&parsed, name)?;
            AuthoringCommand::ClearAdditionalActions {
                run: parsed.run,
                page: parsed.page.map(|page| page - 1),
                out,
            }
        }
        "set-collection" => {
            take_file(&mut parsed, name)?;
            refuse_extra(&parsed, name)?;
            let collection = parsed.json_file.ok_or_else(|| {
                Failure::usage(format!("`{name}` needs `--collection <json-file>`"))
            })?;
            AuthoringCommand::SetCollection {
                run: parsed.run,
                collection,
                out,
            }
        }
        "clear-collection" => {
            take_file(&mut parsed, name)?;
            refuse_extra(&parsed, name)?;
            AuthoringCommand::ClearCollection {
                run: parsed.run,
                out,
            }
        }
        "set-annotation-reply" => {
            take_file(&mut parsed, name)?;
            refuse_extra(&parsed, name)?;
            let page = parsed
                .page
                .ok_or_else(|| Failure::usage(format!("`{name}` needs `--page <n>`")))?;
            let annotation = parsed
                .annotation
                .ok_or_else(|| Failure::usage(format!("`{name}` needs `--annotation <n>`")))?;
            let target = parsed
                .target
                .ok_or_else(|| Failure::usage(format!("`{name}` needs `--target <n>`")))?;
            AuthoringCommand::SetAnnotationReply {
                run: parsed.run,
                page: page - 1,
                annotation: annotation - 1,
                target: target - 1,
                kind: parsed.kind,
                out,
            }
        }
        "clear-annotation-reply" => {
            take_file(&mut parsed, name)?;
            refuse_extra(&parsed, name)?;
            let page = parsed
                .page
                .ok_or_else(|| Failure::usage(format!("`{name}` needs `--page <n>`")))?;
            let annotation = parsed
                .annotation
                .ok_or_else(|| Failure::usage(format!("`{name}` needs `--annotation <n>`")))?;
            AuthoringCommand::ClearAnnotationReply {
                run: parsed.run,
                page: page - 1,
                annotation: annotation - 1,
                out,
            }
        }
        "set-field-options" => {
            take_file(&mut parsed, name)?;
            if parsed.positional.len() != 1 {
                return Err(Failure::usage(format!("`{name}` needs <file> <field>")));
            }
            let field = parsed.positional.remove(0);
            let options = parsed
                .json_file
                .ok_or_else(|| Failure::usage(format!("`{name}` needs `--options <json-file>`")))?;
            AuthoringCommand::SetFieldOptions {
                run: parsed.run,
                field,
                options,
                out,
            }
        }
        "clear-field-options" => {
            take_file(&mut parsed, name)?;
            if parsed.positional.len() != 1 {
                return Err(Failure::usage(format!("`{name}` needs <file> <field>")));
            }
            let field = parsed.positional.remove(0);
            AuthoringCommand::ClearFieldOptions {
                run: parsed.run,
                field,
                out,
            }
        }
        other => return Err(Failure::usage(format!("unknown command `{other}`"))),
    };
    Ok(Command::Authoring(command))
}
