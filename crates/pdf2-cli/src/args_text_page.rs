//! Command-line parser for `add-text-page`.

use std::path::PathBuf;

use crate::args::{Failure, Run, value};

/// Parsed `add-text-page` options.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct AddTextPage {
    /// Shared run options.
    pub(crate) run: Run,
    /// Lines given as `--text`, laid out top-down when no `--lines` file is used.
    pub(crate) texts: Vec<String>,
    /// Font size in points for `--text` lines.
    pub(crate) size: f64,
    /// JSON file containing an array of `{text, x, y, size}` line objects.
    pub(crate) lines: Option<PathBuf>,
    /// Page width in points; defaults to the first page's box or US Letter.
    pub(crate) width: Option<f64>,
    /// Page height in points; defaults to the first page's box or US Letter.
    pub(crate) height: Option<f64>,
    /// Where to write the updated document.
    pub(crate) out: PathBuf,
}

/// Whether `name` is handled by this module.
pub(crate) fn is_command(name: &str) -> bool {
    name == "add-text-page"
}

fn positive(text: &str, option: &str) -> Result<f64, Failure> {
    let value: f64 = text.parse().map_err(|_| {
        Failure::usage(format!(
            "`{option}` needs a finite positive number, got `{text}`"
        ))
    })?;
    if !value.is_finite() || value <= 0.0 {
        return Err(Failure::usage(format!(
            "`{option}` needs a finite positive number, got `{text}`"
        )));
    }
    Ok(value)
}

/// Parse the arguments of `add-text-page`.
pub(crate) fn parse(args: &[String]) -> Result<AddTextPage, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut texts = Vec::new();
    let mut size = 12.0_f64;
    let mut size_given = false;
    let mut lines: Option<PathBuf> = None;
    let mut width = None;
    let mut height = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--password" | "-p" => {
                run.password = value(args, index)?.as_bytes().to_vec();
                index += 2;
            }
            "--out" => {
                out = Some(PathBuf::from(value(args, index)?));
                index += 2;
            }
            "--text" => {
                texts.push(value(args, index)?.to_owned());
                index += 2;
            }
            "--size" => {
                size = positive(value(args, index)?, "--size")?;
                size_given = true;
                index += 2;
            }
            "--lines" => {
                if lines.is_some() {
                    return Err(Failure::usage("only one `--lines` file may be given"));
                }
                lines = Some(PathBuf::from(value(args, index)?));
                index += 2;
            }
            "--width" => {
                width = Some(positive(value(args, index)?, "--width")?);
                index += 2;
            }
            "--height" => {
                height = Some(positive(value(args, index)?, "--height")?);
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
    let out = out.ok_or_else(|| Failure::usage("`add-text-page` needs `--out <path>`"))?;
    if texts.is_empty() && lines.is_none() {
        return Err(Failure::usage(
            "`add-text-page` needs `--text <string>` or `--lines <json-file>`",
        ));
    }
    if !texts.is_empty() && lines.is_some() {
        return Err(Failure::usage("`--text` and `--lines` cannot be combined"));
    }
    if size_given && lines.is_some() {
        return Err(Failure::usage("`--size` applies only to `--text`"));
    }
    Ok(AddTextPage {
        run,
        texts,
        size,
        lines,
        width,
        height,
        out,
    })
}
