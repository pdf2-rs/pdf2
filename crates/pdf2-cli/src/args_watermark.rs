//! `watermark-annotations`: list a page's `/Watermark` annotations.

use std::path::PathBuf;

use crate::args::{Command, Failure, Run, value};
use crate::args_annotations::page_value;

/// A parsed `watermark-annotations` command.
#[derive(Debug, Clone, PartialEq)]
pub struct WatermarkAnnotations {
    /// Shared run options.
    pub run: Run,
    /// Page to inspect, numbered from 1.
    pub page: usize,
}

/// Whether `name` is the `watermark-annotations` command.
pub(crate) fn is_command(name: &str) -> bool {
    name == "watermark-annotations"
}

/// Parse `watermark-annotations` options: one page and the document.
pub(crate) fn parse(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut page: Option<usize> = None;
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
            "--page" | "-n" => {
                page = Some(page_value(args, at, "--page")?);
                at += 2;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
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
    let run = Run {
        file: file.ok_or_else(|| Failure::usage("missing <file>"))?,
        ..run
    };
    let page = page.ok_or_else(|| Failure::usage("`watermark-annotations` needs `--page <n>`"))?;
    Ok(Command::WatermarkAnnotations(WatermarkAnnotations {
        run,
        page,
    }))
}
