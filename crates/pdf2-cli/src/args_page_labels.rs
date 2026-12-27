//! Command-line parser for `set-page-labels`: either one range from
//! `--start`/`--style`/`--prefix`/`--first`, or an array of ranges from
//! `--ranges <json-file>`. The two forms are mutually exclusive.

use std::path::PathBuf;

use crate::args::{Failure, Run, value};

/// Where `set-page-labels` gets its page-label ranges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PageLabelRanges {
    /// One range from the single-range flags; `start` is zero-based.
    Single {
        /// Zero-based first page index.
        start: usize,
        /// `/S` style name.
        style: Option<String>,
        /// `/P` prefix text.
        prefix: Option<String>,
        /// `/St` first number.
        first: i64,
    },
    /// Ranges read from the JSON file given by `--ranges`.
    Json(PathBuf),
}

/// A parsed `set-page-labels` command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SetPageLabels {
    /// Shared run options.
    pub run: Run,
    /// Single-range or JSON-file input.
    pub ranges: PageLabelRanges,
    /// Where to write the updated document.
    pub out: PathBuf,
}

/// Parse `set-page-labels <file> ... --out <path>`.
pub(crate) fn parse(args: &[String]) -> Result<SetPageLabels, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut start: Option<usize> = None;
    let mut style: Option<String> = None;
    let mut prefix: Option<String> = None;
    let mut first: Option<i64> = None;
    let mut ranges: Option<PathBuf> = None;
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
            "--start" => {
                let text = value(args, index)?;
                let number: usize = text.parse().map_err(|_| {
                    Failure::usage(format!("`--start` needs a page number, got `{text}`"))
                })?;
                if number == 0 {
                    return Err(Failure::usage("`--start` counts from 1"));
                }
                start = Some(number);
                index += 2;
            }
            "--style" => {
                style = Some(value(args, index)?.to_owned());
                index += 2;
            }
            "--prefix" => {
                prefix = Some(value(args, index)?.to_owned());
                index += 2;
            }
            "--first" => {
                let text = value(args, index)?;
                let number: i64 = text.parse().map_err(|_| {
                    Failure::usage(format!("`--first` needs a positive number, got `{text}`"))
                })?;
                if number < 1 {
                    return Err(Failure::usage("`--first` must be at least 1"));
                }
                first = Some(number);
                index += 2;
            }
            "--ranges" => {
                ranges = Some(PathBuf::from(value(args, index)?));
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
    let out = out.ok_or_else(|| Failure::usage("`set-page-labels` needs `--out <path>`"))?;
    if ranges.is_some()
        && (start.is_some() || style.is_some() || prefix.is_some() || first.is_some())
    {
        return Err(Failure::usage(
            "`--ranges` cannot be combined with `--start`, `--style`, `--prefix` or `--first`",
        ));
    }
    let ranges = match ranges {
        Some(path) => PageLabelRanges::Json(path),
        None => {
            let start = start.ok_or_else(|| {
                Failure::usage("`set-page-labels` needs `--start <n>` or `--ranges <json-file>`")
            })?;
            PageLabelRanges::Single {
                start: start - 1,
                style,
                prefix,
                first: first.unwrap_or(1),
            }
        }
    };
    Ok(SetPageLabels { run, ranges, out })
}
