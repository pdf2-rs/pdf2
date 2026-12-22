//! Command-line parsers for catalog and page-label authoring commands:
//! viewer preferences, page mode, page layout and clearing page labels.

use std::path::PathBuf;

use crate::args::{Command, Failure, Run, value};
use crate::args_annotations::page_value;
use crate::authoring_command::AuthoringCommand;

const NAMES: &[&str] = &[
    "set-viewer-preferences",
    "clear-viewer-preferences",
    "clear-page-labels",
    "set-page-mode",
    "set-page-layout",
    "set-language",
    "clear-language",
    "set-marked",
    "set-open-action",
    "clear-open-action",
];

/// Whether `name` is one of the document-catalog authoring commands.
pub(crate) fn is_command(name: &str) -> bool {
    NAMES.contains(&name)
}

/// Parse the arguments following one of the catalog authoring commands.
pub(crate) fn parse(name: &str, args: &[String]) -> Result<Command, Failure> {
    let command = match name {
        "set-viewer-preferences" => parse_set_viewer_preferences(args)?,
        "clear-viewer-preferences" => parse_clear(args, "clear-viewer-preferences")?,
        "clear-page-labels" => parse_clear(args, "clear-page-labels")?,
        "set-page-mode" => parse_set_catalog_name(args, "set-page-mode", "--mode")?,
        "set-page-layout" => parse_set_catalog_name(args, "set-page-layout", "--layout")?,
        "set-language" => parse_set_language(args)?,
        "clear-language" => parse_clear(args, "clear-language")?,
        "set-marked" => parse_set_marked(args)?,
        "set-open-action" => parse_set_open_action(args)?,
        "clear-open-action" => parse_clear(args, "clear-open-action")?,
        other => return Err(Failure::usage(format!("unknown command `{other}`"))),
    };
    Ok(Command::Authoring(command))
}

/// Consume a shared option (`--password`, `--json`, `--out`). Returns whether
/// `at` was advanced.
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

fn finish(
    run: Run,
    file: Option<PathBuf>,
    command: &str,
    out: Option<PathBuf>,
) -> Result<(Run, PathBuf), Failure> {
    let file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    let out = out.ok_or_else(|| Failure::usage(format!("`{command}` needs `--out <path>`")))?;
    Ok((Run { file, ..run }, out))
}

fn parse_set_viewer_preferences(args: &[String]) -> Result<AuthoringCommand, Failure> {
    let mut run = Run::default();
    let mut file = None;
    let mut out = None;
    let mut preferences = None;
    let mut at = 0;
    while at < args.len() {
        if common(args, &mut at, &mut run, &mut out)? {
            continue;
        }
        match args[at].as_str() {
            "--preferences" => {
                preferences = Some(PathBuf::from(value(args, at)?));
                at += 2;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                if file.is_some() {
                    return Err(Failure::usage("only one file may be given"));
                }
                file = Some(PathBuf::from(value));
                at += 1;
            }
        }
    }
    let (run, out) = finish(run, file, "set-viewer-preferences", out)?;
    let preferences = preferences.ok_or_else(|| {
        Failure::usage("`set-viewer-preferences` needs `--preferences <json-file>`")
    })?;
    Ok(AuthoringCommand::SetViewerPreferences {
        run,
        preferences,
        out,
    })
}

fn parse_clear(args: &[String], command: &str) -> Result<AuthoringCommand, Failure> {
    let mut run = Run::default();
    let mut file = None;
    let mut out = None;
    let mut at = 0;
    while at < args.len() {
        if common(args, &mut at, &mut run, &mut out)? {
            continue;
        }
        match args[at].as_str() {
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                if file.is_some() {
                    return Err(Failure::usage("only one file may be given"));
                }
                file = Some(PathBuf::from(value));
                at += 1;
            }
        }
    }
    let (run, out) = finish(run, file, command, out)?;
    match command {
        "clear-viewer-preferences" => Ok(AuthoringCommand::ClearViewerPreferences { run, out }),
        "clear-page-labels" => Ok(AuthoringCommand::ClearPageLabels { run, out }),
        "clear-language" => Ok(AuthoringCommand::ClearLanguage { run, out }),
        "clear-open-action" => Ok(AuthoringCommand::ClearOpenAction { run, out }),
        other => Err(Failure::usage(format!("unknown command `{other}`"))),
    }
}

fn parse_set_language(args: &[String]) -> Result<AuthoringCommand, Failure> {
    let mut run = Run::default();
    let mut file = None;
    let mut out = None;
    let mut language = None;
    let mut at = 0;
    while at < args.len() {
        if common(args, &mut at, &mut run, &mut out)? {
            continue;
        }
        if args[at] == "--language" {
            let text = value(args, at)?;
            if text.is_empty() {
                return Err(Failure::usage("`--language` must not be empty"));
            }
            language = Some(text.to_owned());
            at += 2;
            continue;
        }
        let current = args[at].as_str();
        if current.starts_with('-') {
            return Err(Failure::usage(format!("unknown option `{current}`")));
        }
        if file.is_some() {
            return Err(Failure::usage("only one file may be given"));
        }
        file = Some(PathBuf::from(current));
        at += 1;
    }
    let (run, out) = finish(run, file, "set-language", out)?;
    let language =
        language.ok_or_else(|| Failure::usage("`set-language` needs `--language <tag>`"))?;
    Ok(AuthoringCommand::SetLanguage { run, language, out })
}

fn parse_set_marked(args: &[String]) -> Result<AuthoringCommand, Failure> {
    let mut run = Run::default();
    let mut file = None;
    let mut out = None;
    let mut marked = true;
    let mut at = 0;
    while at < args.len() {
        if common(args, &mut at, &mut run, &mut out)? {
            continue;
        }
        match args[at].as_str() {
            "--off" => {
                marked = false;
                at += 1;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                if file.is_some() {
                    return Err(Failure::usage("only one file may be given"));
                }
                file = Some(PathBuf::from(value));
                at += 1;
            }
        }
    }
    let (run, out) = finish(run, file, "set-marked", out)?;
    Ok(AuthoringCommand::SetMarked { run, marked, out })
}

fn parse_set_open_action(args: &[String]) -> Result<AuthoringCommand, Failure> {
    let mut run = Run::default();
    let mut file = None;
    let mut out = None;
    let mut uri = None;
    let mut page = None;
    let mut destination = None;
    let mut at = 0;
    while at < args.len() {
        if common(args, &mut at, &mut run, &mut out)? {
            continue;
        }
        match args[at].as_str() {
            "--uri" => {
                uri = Some(value(args, at)?.to_owned());
                at += 2;
            }
            "--dest" => {
                destination = Some(value(args, at)?.to_owned());
                at += 2;
            }
            "--page" | "-n" => {
                page = Some(page_value(args, at, "--page")?);
                at += 2;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                if file.is_some() {
                    return Err(Failure::usage("only one file may be given"));
                }
                file = Some(PathBuf::from(value));
                at += 1;
            }
        }
    }
    let targets = usize::from(uri.is_some())
        + usize::from(page.is_some())
        + usize::from(destination.is_some());
    if targets != 1 {
        return Err(Failure::usage(
            "`set-open-action` needs exactly one of `--uri <uri>`, `--page <n>` or `--dest <name>`",
        ));
    }
    let (run, out) = finish(run, file, "set-open-action", out)?;
    Ok(AuthoringCommand::SetOpenAction {
        run,
        uri,
        page,
        destination,
        out,
    })
}

fn parse_set_catalog_name(
    args: &[String],
    command: &str,
    option: &str,
) -> Result<AuthoringCommand, Failure> {
    let mut run = Run::default();
    let mut file = None;
    let mut out = None;
    let mut name: Option<String> = None;
    let mut at = 0;
    while at < args.len() {
        if common(args, &mut at, &mut run, &mut out)? {
            continue;
        }
        if args[at] == option {
            name = Some(value(args, at)?.to_owned());
            at += 2;
            continue;
        }
        let current = args[at].as_str();
        if current.starts_with('-') {
            return Err(Failure::usage(format!("unknown option `{current}`")));
        }
        if file.is_some() {
            return Err(Failure::usage("only one file may be given"));
        }
        file = Some(PathBuf::from(current));
        at += 1;
    }
    let (run, out) = finish(run, file, command, out)?;
    let name =
        name.ok_or_else(|| Failure::usage(format!("`{command}` needs `{option} <name|none>`")))?;
    let parsed = if name == "none" { None } else { Some(name) };
    if command == "set-page-mode" {
        if let Some(mode) = parsed.as_deref()
            && !matches!(
                mode,
                "UseNone" | "UseOutlines" | "UseThumbs" | "FullScreen" | "UseOC" | "UseAttachments"
            )
        {
            return Err(Failure::usage(format!(
                "unknown page mode `{mode}` (use UseNone, UseOutlines, UseThumbs, FullScreen, UseOC, UseAttachments or none)"
            )));
        }
        Ok(AuthoringCommand::SetPageMode {
            run,
            mode: parsed,
            out,
        })
    } else {
        if let Some(layout) = parsed.as_deref()
            && !matches!(
                layout,
                "SinglePage"
                    | "OneColumn"
                    | "TwoColumnLeft"
                    | "TwoColumnRight"
                    | "TwoPageLeft"
                    | "TwoPageRight"
            )
        {
            return Err(Failure::usage(format!(
                "unknown page layout `{layout}` (use SinglePage, OneColumn, TwoColumnLeft, TwoColumnRight, TwoPageLeft, TwoPageRight or none)"
            )));
        }
        Ok(AuthoringCommand::SetPageLayout {
            run,
            layout: parsed,
            out,
        })
    }
}
