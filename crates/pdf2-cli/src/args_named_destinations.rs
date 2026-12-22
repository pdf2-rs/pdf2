//! Command-line parsers for named-destination authoring commands:
//! `set-named-destinations` and `clear-named-destinations`.

use std::path::PathBuf;

use crate::args::{Failure, Run, value};
use crate::authoring_command::AuthoringCommand;

fn common(
    args: &[String],
    at: &mut usize,
    run: &mut Run,
    out: &mut Option<PathBuf>,
) -> Result<bool, Failure> {
    match args[*at].as_str() {
        "--password" | "-p" => {
            run.password = value(args, *at)?.as_bytes().to_vec();
            *at += 2;
            Ok(true)
        }
        "--json" => {
            run.json = true;
            *at += 1;
            Ok(true)
        }
        "--out" => {
            *out = Some(PathBuf::from(value(args, *at)?));
            *at += 2;
            Ok(true)
        }
        _ => Ok(false),
    }
}

fn file_and_out(args: &[String], command: &str) -> Result<(Run, PathBuf), Failure> {
    let mut run = Run::default();
    let mut file = None;
    let mut out = None;
    let mut at = 0;
    while at < args.len() {
        if common(args, &mut at, &mut run, &mut out)? {
            continue;
        }
        let option = args[at].as_str();
        if option.starts_with('-') {
            return Err(Failure::usage(format!("unknown option `{option}`")));
        }
        if file.is_some() {
            return Err(Failure::usage("only one file may be given"));
        }
        file = Some(PathBuf::from(option));
        at += 1;
    }
    let file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    let out = out.ok_or_else(|| Failure::usage(format!("`{command}` needs `--out <path>`")))?;
    Ok((Run { file, ..run }, out))
}

/// Parse `set-named-destinations <file> --destinations <json-file> --out <path>`.
pub(crate) fn parse_set(args: &[String]) -> Result<AuthoringCommand, Failure> {
    let mut run = Run::default();
    let mut file = None;
    let mut out = None;
    let mut destinations = None;
    let mut at = 0;
    while at < args.len() {
        if args[at] == "--destinations" {
            destinations = Some(PathBuf::from(value(args, at)?));
            at += 2;
            continue;
        }
        if common(args, &mut at, &mut run, &mut out)? {
            continue;
        }
        let option = args[at].as_str();
        if option.starts_with('-') {
            return Err(Failure::usage(format!("unknown option `{option}`")));
        }
        if file.is_some() {
            return Err(Failure::usage("only one file may be given"));
        }
        file = Some(PathBuf::from(option));
        at += 1;
    }
    let file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    let destinations = destinations.ok_or_else(|| {
        Failure::usage("`set-named-destinations` needs `--destinations <json-file>`")
    })?;
    let out = out.ok_or_else(|| Failure::usage("`set-named-destinations` needs `--out <path>`"))?;
    Ok(AuthoringCommand::SetNamedDestinations {
        run: Run { file, ..run },
        destinations,
        out,
    })
}

/// Parse `clear-named-destinations <file> --out <path>`.
pub(crate) fn parse_clear(args: &[String]) -> Result<AuthoringCommand, Failure> {
    let (run, out) = file_and_out(args, "clear-named-destinations")?;
    Ok(AuthoringCommand::ClearNamedDestinations { run, out })
}
