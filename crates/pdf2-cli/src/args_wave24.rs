//! Command-line parsers for wave 24 authoring commands: structured `/A`
//! actions on link annotations, form fields and outline items.

use std::path::PathBuf;

use crate::args::{Command, Failure, Run, value};
use crate::args_annotations::{check_rect, page_value, rect_value};

const NAMES: &[&str] = &[
    "set-field-action",
    "clear-field-action",
    "add-link-action",
    "set-link-action",
    "clear-link-action",
];

/// Whether `name` is one of the wave 24 authoring commands.
pub(crate) fn is_command(name: &str) -> bool {
    NAMES.contains(&name)
}

/// A parsed wave 24 command.
#[derive(Debug, Clone, PartialEq)]
pub enum Wave24Command {
    /// Set one form field's `/A` action.
    SetField {
        /// Shared run options.
        run: Run,
        /// Fully-qualified field name.
        field: String,
        /// Action JSON file.
        spec: PathBuf,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// Clear one form field's `/A` action.
    ClearField {
        /// Shared run options.
        run: Run,
        /// Fully-qualified field name.
        field: String,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// Add a link annotation carrying a structured action.
    AddLink {
        /// Shared run options.
        run: Run,
        /// Zero-based page index.
        page: usize,
        /// Link rectangle `x0 y0 x1 y1`.
        rect: [f64; 4],
        /// Action JSON file.
        spec: PathBuf,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// Replace one link annotation's action.
    SetLink {
        /// Shared run options.
        run: Run,
        /// Zero-based page index.
        page: usize,
        /// Zero-based annotation index.
        index: usize,
        /// Action JSON file.
        spec: PathBuf,
        /// Where to write the updated document.
        out: PathBuf,
    },
    /// Remove one link annotation's action and `/Dest` target.
    ClearLink {
        /// Shared run options.
        run: Run,
        /// Zero-based page index.
        page: usize,
        /// Zero-based annotation index.
        index: usize,
        /// Where to write the updated document.
        out: PathBuf,
    },
}

struct Parsed {
    run: Run,
    out: Option<PathBuf>,
    page: Option<usize>,
    rect: Option<[f64; 4]>,
    index: Option<usize>,
    spec: Option<PathBuf>,
    positional: Vec<String>,
}

fn positive(text: &str, option: &str) -> Result<usize, Failure> {
    let number: usize = text
        .parse()
        .map_err(|_| Failure::usage(format!("`{option}` needs a number")))?;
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
        rect: None,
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
            "--rect" => {
                parsed.rect = Some(rect_value(args, at)?);
                check_rect(parsed.rect.expect("rect"), false)?;
                at += 5;
            }
            "--index" => {
                parsed.index = Some(positive(value(args, at)?, "--index")?);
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
    Ok(parsed)
}

/// Parse one wave 24 command line.
pub(crate) fn parse(name: &str, args: &[String]) -> Result<Command, Failure> {
    let mut parsed = parse_options(args)?;
    let out = parsed
        .out
        .clone()
        .ok_or_else(|| Failure::usage(format!("`{name}` needs `--out <path>`")))?;
    let spec = || {
        parsed
            .spec
            .clone()
            .ok_or_else(|| Failure::usage(format!("`{name}` needs `--spec <json-file>`")))
    };
    let page = || {
        parsed
            .page
            .ok_or_else(|| Failure::usage(format!("`{name}` needs `--page <n>`")))
            .map(|page| page - 1)
    };
    let index = || {
        parsed
            .index
            .ok_or_else(|| Failure::usage(format!("`{name}` needs `--index <n>`")))
            .map(|index| index - 1)
    };
    let command = match name {
        "set-field-action" | "clear-field-action" => {
            if parsed.positional.len() != 2 {
                return Err(Failure::usage(format!("`{name}` takes <file> <field>")));
            }
            let file = PathBuf::from(parsed.positional.remove(0));
            let field = parsed.positional.remove(0);
            parsed.run.file = file;
            if name == "set-field-action" {
                Wave24Command::SetField {
                    run: parsed.run,
                    field,
                    spec: spec()?,
                    out,
                }
            } else {
                Wave24Command::ClearField {
                    run: parsed.run,
                    field,
                    out,
                }
            }
        }
        "add-link-action" | "set-link-action" | "clear-link-action" => {
            if parsed.positional.len() != 1 {
                return Err(Failure::usage(format!("`{name}` takes one <file>")));
            }
            parsed.run.file = PathBuf::from(parsed.positional.remove(0));
            let page = page()?;
            if name == "add-link-action" {
                let rect = parsed.rect.ok_or_else(|| {
                    Failure::usage(format!("`{name}` needs `--rect x0 y0 x1 y1`"))
                })?;
                Wave24Command::AddLink {
                    run: parsed.run,
                    page,
                    rect,
                    spec: spec()?,
                    out,
                }
            } else if name == "set-link-action" {
                Wave24Command::SetLink {
                    run: parsed.run,
                    page,
                    index: index()?,
                    spec: spec()?,
                    out,
                }
            } else {
                Wave24Command::ClearLink {
                    run: parsed.run,
                    page,
                    index: index()?,
                    out,
                }
            }
        }
        other => return Err(Failure::usage(format!("unknown command `{other}`"))),
    };
    Ok(Command::Wave24(command))
}
