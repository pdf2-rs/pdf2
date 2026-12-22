//! Command-line parsers for page presentation authoring: `/Trans`, `/Dur`
//! and `/Tabs`.

use std::path::PathBuf;

use crate::args::{Command, Failure, Run, value};
use crate::args_annotations::page_value;
use crate::authoring_command::AuthoringCommand;

const NAMES: &[&str] = &[
    "set-transition",
    "clear-transition",
    "set-duration",
    "clear-duration",
    "set-tab-order",
    "clear-tab-order",
];

/// Whether `name` is one of the page presentation commands.
pub(crate) fn is_command(name: &str) -> bool {
    NAMES.contains(&name)
}

/// Parse the arguments following one of these commands.
pub(crate) fn parse(name: &str, args: &[String]) -> Result<Command, Failure> {
    let mut run = Run::default();
    let mut file = None;
    let mut out = None;
    let mut page = None;
    let mut style = None;
    let mut duration = None;
    let mut seconds = None;
    let mut order = None;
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
            "--out" => {
                out = Some(PathBuf::from(value(args, at)?));
                at += 2;
            }
            "--page" | "-n" => {
                page = Some(page_value(args, at, "--page")?);
                at += 2;
            }
            "--style" => {
                style = Some(value(args, at)?.to_owned());
                at += 2;
            }
            "--duration" => {
                duration = Some(parse_finite(args, at, "--duration")?);
                at += 2;
            }
            "--seconds" => {
                seconds = Some(parse_finite(args, at, "--seconds")?);
                at += 2;
            }
            "--order" => {
                order = Some(value(args, at)?.to_owned());
                at += 2;
            }
            other if other.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{other}`")));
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
    let file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    let out = out.ok_or_else(|| Failure::usage(format!("`{name}` needs `--out <path>`")))?;
    let page = page.ok_or_else(|| Failure::usage(format!("`{name}` needs `--page <n>`")))?;
    let run = Run { file, ..run };
    let command = match name {
        "set-transition" => {
            let style =
                style.ok_or_else(|| Failure::usage("`set-transition` needs `--style <name>`"))?;
            AuthoringCommand::SetTransition {
                run,
                page,
                style,
                duration,
                out,
            }
        }
        "clear-transition" => AuthoringCommand::ClearTransition { run, page, out },
        "set-duration" => {
            let seconds =
                seconds.ok_or_else(|| Failure::usage("`set-duration` needs `--seconds <n>`"))?;
            AuthoringCommand::SetDuration {
                run,
                page,
                seconds,
                out,
            }
        }
        "clear-duration" => AuthoringCommand::ClearDuration { run, page, out },
        "set-tab-order" => {
            let order =
                order.ok_or_else(|| Failure::usage("`set-tab-order` needs `--order <R|C|S|A>`"))?;
            AuthoringCommand::SetTabOrder {
                run,
                page,
                order,
                out,
            }
        }
        "clear-tab-order" => AuthoringCommand::ClearTabOrder { run, page, out },
        other => return Err(Failure::usage(format!("unknown command `{other}`"))),
    };
    Ok(Command::Authoring(command))
}

fn parse_finite(args: &[String], at: usize, option: &str) -> Result<f64, Failure> {
    let text = value(args, at)?;
    let number: f64 = text
        .parse()
        .map_err(|_| Failure::usage(format!("`{option}` needs a number, got `{text}`")))?;
    if !number.is_finite() {
        return Err(Failure::usage(format!(
            "`{option}` needs a finite number, got `{text}`"
        )));
    }
    Ok(number)
}
