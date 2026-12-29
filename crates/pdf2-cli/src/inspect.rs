//! Grouped read-only inspection commands: `images` and `fonts`.

use std::path::PathBuf;

use pdf2::{Document, ObjectId};

use crate::args::{Command, Failure, Run, Selection, value};
use crate::commands::at;
use crate::{inspect_fonts, inspect_images};

/// A parsed grouped inspection command.
#[derive(Debug, Clone, PartialEq)]
pub enum InspectCommand {
    /// `images`: image XObjects and inline images used by selected pages.
    Images {
        /// Shared run options.
        run: Run,
        /// Selected page or every page.
        selection: Selection,
        /// Zero-based image index to extract, when `--extract` was given.
        extract: Option<usize>,
        /// Output path for `--extract`.
        out: Option<PathBuf>,
    },
    /// `fonts`: font resources used by selected pages, or extract one program.
    Fonts {
        /// Shared run options.
        run: Run,
        /// Selected page or every page.
        selection: Selection,
        /// Font resource name whose program bytes are extracted.
        extract: Option<String>,
        /// Where to write the extracted program; stdout when absent.
        out: Option<PathBuf>,
    },
}

/// Whether `name` is one of the grouped inspection commands.
pub fn is_command(name: &str) -> bool {
    matches!(name, "images" | "fonts")
}

/// Parse a grouped inspection command line.
pub fn parse(name: &str, args: &[String]) -> Result<Command, Failure> {
    match name {
        "images" => parse_images(args),
        "fonts" => parse_fonts(args),
        _ => Err(Failure::usage(format!("unknown command `{name}`"))),
    }
}

/// `images` options: page selection plus `--extract <index> --out <path>`.
fn parse_images(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut page: Option<usize> = None;
    let mut all = false;
    let mut extract: Option<usize> = None;
    let mut out: Option<PathBuf> = None;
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
            "--page" | "-n" => {
                let text = value(args, index)?;
                let number: usize = text.parse().map_err(|_| {
                    Failure::usage(format!("`--page` needs a number, got `{text}`"))
                })?;
                if number == 0 {
                    return Err(Failure::usage("`--page` counts from 1"));
                }
                page = Some(number);
                index += 2;
            }
            "--all" | "-a" => {
                all = true;
                index += 1;
            }
            "--extract" => {
                let text = value(args, index)?;
                extract = Some(text.parse().map_err(|_| {
                    Failure::usage(format!("`--extract` needs a number, got `{text}`"))
                })?);
                index += 2;
            }
            "--out" => {
                out = Some(PathBuf::from(value(args, index)?));
                index += 2;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                if file.is_some() {
                    return Err(Failure::usage("only one file may be given"));
                }
                file = Some(PathBuf::from(value));
                index += 1;
            }
        }
    }
    run.file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    if all && page.is_some() {
        return Err(Failure::usage("`--page` and `--all` cannot be combined"));
    }
    if all && extract.is_some() {
        return Err(Failure::usage("`--extract` needs one page, not `--all`"));
    }
    if out.is_some() && extract.is_none() {
        return Err(Failure::usage("`--out` needs `--extract <index>`"));
    }
    if extract.is_some() && out.is_none() {
        return Err(Failure::usage("`--extract` needs `--out <path>`"));
    }
    Ok(Command::Inspect(InspectCommand::Images {
        run,
        selection: page.map_or(Selection::Page(1), Selection::Page),
        extract,
        out,
    }))
}

/// `fonts` options: page selection plus optional `--extract <name> [--out]`.
fn parse_fonts(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut page: Option<usize> = None;
    let mut all = false;
    let mut extract: Option<String> = None;
    let mut out: Option<PathBuf> = None;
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
            "--page" | "-n" => {
                let text = value(args, index)?;
                let number: usize = text.parse().map_err(|_| {
                    Failure::usage(format!("`--page` needs a number, got `{text}`"))
                })?;
                if number == 0 {
                    return Err(Failure::usage("`--page` counts from 1"));
                }
                page = Some(number);
                index += 2;
            }
            "--all" | "-a" => {
                all = true;
                index += 1;
            }
            "--extract" => {
                extract = Some(value(args, index)?.to_owned());
                index += 2;
            }
            "--out" => {
                out = Some(PathBuf::from(value(args, index)?));
                index += 2;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                if file.is_some() {
                    return Err(Failure::usage("only one file may be given"));
                }
                file = Some(PathBuf::from(value));
                index += 1;
            }
        }
    }
    run.file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    if all && page.is_some() {
        return Err(Failure::usage("`--page` and `--all` cannot be combined"));
    }
    if out.is_some() && extract.is_none() {
        return Err(Failure::usage("`--out` needs `--extract <name>`"));
    }
    if all && extract.is_some() {
        return Err(Failure::usage("`--extract` needs one page, not `--all`"));
    }
    let selection = if all {
        Selection::All
    } else {
        Selection::Page(page.unwrap_or(1))
    };
    Ok(Command::Inspect(InspectCommand::Fonts {
        run,
        selection,
        extract,
        out,
    }))
}

/// Run a parsed inspection command.
pub fn run(command: &InspectCommand) -> Result<(), Failure> {
    match command {
        InspectCommand::Images {
            run,
            selection,
            extract,
            out,
        } => inspect_images::run(run, *selection, *extract, out.as_deref()),
        InspectCommand::Fonts {
            run,
            selection,
            extract,
            out,
        } => inspect_fonts::run(run, *selection, extract.as_deref(), out.as_deref()),
    }
}

/// The selected pages, numbered from 1, refusing a page past the last one.
pub(crate) fn selected_pages(
    document: &Document,
    run: &Run,
    selection: Selection,
) -> Result<Vec<usize>, Failure> {
    let count = document.page_count().map_err(|error| at(run, error))?;
    match selection {
        Selection::All => Ok((1..=count).collect()),
        Selection::Page(page) => {
            if page > count {
                return Err(Failure::input(format!(
                    "{}: page {page} does not exist (the document has {count})",
                    crate::commands::display(run)
                )));
            }
            Ok(vec![page])
        }
    }
}

/// An object id formatted as `n g`, matching the other CLI commands.
pub(crate) fn object_label(id: ObjectId) -> String {
    format!("{} {}", id.number, id.generation)
}

/// Write an optional integer as a JSON number or `null`.
pub(crate) fn write_int(out: &mut impl std::io::Write, value: Option<i64>) {
    let _ = match value {
        Some(value) => write!(out, "{value}"),
        None => out.write_all(b"null"),
    };
}

/// Write an optional unsigned count as a JSON number or `null`.
pub(crate) fn write_count(out: &mut impl std::io::Write, value: Option<u64>) {
    let _ = match value {
        Some(value) => write!(out, "{value}"),
        None => out.write_all(b"null"),
    };
}

/// Optional integer for human output.
pub(crate) fn int_text(value: Option<i64>) -> String {
    value
        .map(|value| value.to_string())
        .unwrap_or_else(|| "none".to_owned())
}

/// Optional count for human output.
pub(crate) fn count_text(value: Option<u64>) -> String {
    value
        .map(|value| value.to_string())
        .unwrap_or_else(|| "none".to_owned())
}

/// `yes` or `no` for human output.
pub(crate) fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}
