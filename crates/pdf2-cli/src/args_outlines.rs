//! Command-line parser for `set-outlines`.

use std::path::PathBuf;

use crate::args::{Command, Failure, Run, value};

/// `set-outlines` options: the input document, the outline JSON file, an
/// output path, optional password and `--json`.
pub(crate) fn parse_set_outlines(args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut outlines: Option<PathBuf> = None;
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
            "--outlines" => {
                outlines = Some(PathBuf::from(value(args, index)?));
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
    let outlines =
        outlines.ok_or_else(|| Failure::usage("`set-outlines` needs `--outlines <json-file>`"))?;
    let out = out.ok_or_else(|| Failure::usage("`set-outlines` needs `--out <path>`"))?;
    Ok(Command::SetOutlines { run, outlines, out })
}
