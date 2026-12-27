//! Command-line parser for `flatten-annotations`.

use std::path::PathBuf;

use crate::args::{Command, Failure, Run, Selection, value};
use crate::args_annotations::page_value;

/// A parsed `flatten-annotations` command.
#[derive(Debug, Clone, PartialEq)]
pub struct FlattenAnnotations {
    /// Shared run options.
    pub run: Run,
    /// One page or every page.
    pub selection: Selection,
    /// Where to write the updated document.
    pub out: PathBuf,
}

/// `flatten-annotations` options: one page or `--all`, and output.
pub(crate) fn parse_flatten_annotations(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut page: Option<usize> = None;
    let mut all = false;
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
                page = Some(page_value(args, index, "--page")?);
                index += 2;
            }
            "--all" | "-a" => {
                all = true;
                index += 1;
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
    let run = Run {
        file: file.ok_or_else(|| Failure::usage("missing <file>"))?,
        ..run
    };
    if all && page.is_some() {
        return Err(Failure::usage("`--page` and `--all` cannot be combined"));
    }
    let selection = match (page, all) {
        (Some(page), false) => Selection::Page(page),
        (None, true) => Selection::All,
        _ => {
            return Err(Failure::usage(
                "`flatten-annotations` needs `--page <n>` or `--all`",
            ));
        }
    };
    let out = out.ok_or_else(|| Failure::usage("`flatten-annotations` needs `--out <path>`"))?;
    Ok(Command::FlattenAnnotations(FlattenAnnotations {
        run,
        selection,
        out,
    }))
}
