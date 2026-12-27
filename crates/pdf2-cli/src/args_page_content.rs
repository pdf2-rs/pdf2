//! Command-line parser for page content authoring: replacing, appending,
//! prepending and clearing page `/Contents` streams.

use std::path::PathBuf;

use crate::args::{Failure, Run, value};
use crate::args_annotations::page_value;

const NAMES: &[&str] = &[
    "replace-page-content",
    "append-page-content",
    "prepend-page-content",
    "clear-page-content",
];

/// Which page content edit a command performs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageContentAction {
    /// `replace-page-content`: replace `/Contents` with one new stream.
    Replace,
    /// `append-page-content`: add one stream after the existing `/Contents`.
    Append,
    /// `prepend-page-content`: add one stream before the existing `/Contents`.
    Prepend,
    /// `clear-page-content`: remove the page's `/Contents`.
    Clear,
}

/// A parsed page content authoring command.
#[derive(Debug, Clone, PartialEq)]
pub struct PageContentCommand {
    /// Shared run options.
    pub run: Run,
    /// Which edit to apply.
    pub action: PageContentAction,
    /// Page to update, numbered from 1.
    pub page: usize,
    /// File whose raw bytes become the new content stream; required except for
    /// `clear-page-content`.
    pub content_file: Option<PathBuf>,
    /// Where to write the updated document.
    pub out: PathBuf,
}

/// Whether `name` is one of the page content authoring commands.
pub(crate) fn is_command(name: &str) -> bool {
    NAMES.contains(&name)
}

/// Parse the arguments following one of the page content authoring commands.
pub(crate) fn parse(name: &str, args: &[String]) -> Result<PageContentCommand, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut page: Option<usize> = None;
    let mut content_file: Option<PathBuf> = None;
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
            "--content-file" => {
                content_file = Some(PathBuf::from(value(args, index)?));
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
    let file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    let page = page.ok_or_else(|| Failure::usage(format!("`{name}` needs `--page <n>`")))?;
    let out = out.ok_or_else(|| Failure::usage(format!("`{name}` needs `--out <path>`")))?;
    let action = match name {
        "replace-page-content" => PageContentAction::Replace,
        "append-page-content" => PageContentAction::Append,
        "prepend-page-content" => PageContentAction::Prepend,
        "clear-page-content" => PageContentAction::Clear,
        other => return Err(Failure::usage(format!("unknown command `{other}`"))),
    };
    if action == PageContentAction::Clear {
        if content_file.is_some() {
            return Err(Failure::usage(
                "`clear-page-content` takes no `--content-file`",
            ));
        }
    } else if content_file.is_none() {
        return Err(Failure::usage(format!(
            "`{name}` needs `--content-file <path>`"
        )));
    }
    let run = Run { file, ..run };
    Ok(PageContentCommand {
        run,
        action,
        page,
        content_file,
        out,
    })
}
