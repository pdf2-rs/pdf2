//! Command-line parser for the wave 16 `set-annotation-properties` command.

use std::path::PathBuf;

use crate::args::{Command, Failure, Run, value};
use crate::args_annotations::page_value;
use crate::authoring_command::AuthoringCommand;

const NAMES: &[&str] = &["set-annotation-properties"];

/// Whether `name` is one of the wave 16 authoring commands.
pub(crate) fn is_command(name: &str) -> bool {
    NAMES.contains(&name)
}

struct Parsed {
    run: Run,
    out: Option<PathBuf>,
    page: Option<usize>,
    annotation: Option<usize>,
    spec: Option<PathBuf>,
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
            "--annotation" => {
                parsed.annotation = Some(positive(value(args, index)?, "--annotation")?);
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

/// Parse the arguments following `set-annotation-properties`.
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
    let page = parsed
        .page
        .ok_or_else(|| Failure::usage(format!("`{name}` needs `--page <n>`")))?;
    let annotation = parsed
        .annotation
        .ok_or_else(|| Failure::usage(format!("`{name}` needs `--annotation <n>`")))?;
    let spec = parsed
        .spec
        .clone()
        .ok_or_else(|| Failure::usage(format!("`{name}` needs `--spec <json-file>`")))?;
    Ok(Command::Authoring(
        AuthoringCommand::SetAnnotationProperties {
            run: parsed.run,
            page: page - 1,
            annotation: annotation - 1,
            spec,
            out,
        },
    ))
}
