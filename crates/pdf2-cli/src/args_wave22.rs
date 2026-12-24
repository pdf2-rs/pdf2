//! Command-line parsers for wave 22 authoring commands: push-button fields,
//! AcroForm defaults and annotation details.

use std::path::PathBuf;

use crate::args::{Command, Failure, Run, value};
use crate::args_annotations::page_value;

const NAMES: &[&str] = &[
    "add-push-button-field",
    "set-form-defaults",
    "set-annotation-details",
];

pub(crate) fn is_command(name: &str) -> bool {
    NAMES.contains(&name)
}

/// Whether `name` is an AcroForm field flag accepted by `set-field-flag`.
pub(crate) fn is_field_flag(name: &str) -> bool {
    matches!(
        name,
        "read-only"
            | "required"
            | "no-export"
            | "multiline"
            | "comb"
            | "file-select"
            | "do-not-spell-check"
            | "do-not-scroll"
    )
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Wave22Command {
    AddPushButtonField {
        run: Run,
        page: usize,
        spec: PathBuf,
        out: PathBuf,
    },
    SetFormDefaults {
        run: Run,
        spec: PathBuf,
        out: PathBuf,
    },
    SetAnnotationDetails {
        run: Run,
        page: usize,
        annotation: usize,
        spec: PathBuf,
        out: PathBuf,
    },
}

struct Parsed {
    run: Run,
    out: Option<PathBuf>,
    page: Option<usize>,
    index: Option<usize>,
    spec: Option<PathBuf>,
    positional: Vec<String>,
}

pub(crate) fn parse(name: &str, args: &[String]) -> Result<Command, Failure> {
    let mut parsed = Parsed {
        run: Run::default(),
        out: None,
        page: None,
        index: None,
        spec: None,
        positional: Vec::new(),
    };
    let mut at = 0;
    while at < args.len() {
        match args[at].as_str() {
            "--password" | "-p" => {
                parsed.run.password = value(args, at)?.as_bytes().to_vec();
                at += 2;
            }
            "--json" => {
                parsed.run.json = true;
                at += 1;
            }
            "--out" => {
                parsed.out = Some(PathBuf::from(value(args, at)?));
                at += 2;
            }
            "--page" | "-n" => {
                parsed.page = Some(page_value(args, at, "--page")?);
                at += 2;
            }
            "--index" => {
                let number: usize = value(args, at)?
                    .parse()
                    .map_err(|_| Failure::usage("`--index` needs a number"))?;
                if number == 0 {
                    return Err(Failure::usage("`--index` counts from 1"));
                }
                parsed.index = Some(number);
                at += 2;
            }
            "--spec" => {
                parsed.spec = Some(PathBuf::from(value(args, at)?));
                at += 2;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            other => {
                parsed.positional.push(other.to_owned());
                at += 1;
            }
        }
    }
    if parsed.positional.len() != 1 {
        return Err(Failure::usage(format!("`{name}` takes one <file>")));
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
        "add-push-button-field" => {
            let page = parsed
                .page
                .ok_or_else(|| Failure::usage(format!("`{name}` needs `--page <n>`")))?;
            Wave22Command::AddPushButtonField {
                run: parsed.run,
                page: page - 1,
                spec,
                out,
            }
        }
        "set-form-defaults" => Wave22Command::SetFormDefaults {
            run: parsed.run,
            spec,
            out,
        },
        "set-annotation-details" => {
            let page = parsed
                .page
                .ok_or_else(|| Failure::usage(format!("`{name}` needs `--page <n>`")))?;
            let annotation = parsed
                .index
                .ok_or_else(|| Failure::usage(format!("`{name}` needs `--index <n>`")))?;
            Wave22Command::SetAnnotationDetails {
                run: parsed.run,
                page: page - 1,
                annotation: annotation - 1,
                spec,
                out,
            }
        }
        other => return Err(Failure::usage(format!("unknown command `{other}`"))),
    };
    Ok(Command::Wave22(command))
}
