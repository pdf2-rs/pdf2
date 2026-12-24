//! Command-line parsers for the grouped authoring commands: choices, form
//! appearances, and PDF 2.0 metadata (measurements, geospatial, requirements
//! and page piece information).

use std::path::PathBuf;

use crate::args::{Command, Failure, Run, value};
use crate::args_annotations::page_value;
use crate::authoring_command::AuthoringCommand;

const NAMES: &[&str] = &[
    "set-choice",
    "regenerate-form-appearances",
    "set-measurement",
    "clear-measurement",
    "set-geospatial",
    "clear-geospatial",
    "set-requirements",
    "clear-requirements",
    "set-piece-info",
    "clear-piece-info",
    "set-named-destinations",
    "clear-named-destinations",
];

/// Whether `name` is one of the grouped authoring commands.
pub(crate) fn is_command(name: &str) -> bool {
    NAMES.contains(&name)
        || crate::args_document_authoring::is_command(name)
        || crate::args_page_presentation::is_command(name)
        || crate::args_pdf2_catalog::is_command(name)
        || crate::args_wave11::is_command(name)
        || crate::args_wave12::is_command(name)
        || crate::args_wave13::is_command(name)
        || crate::args_wave16::is_command(name)
        || crate::args_wave17::is_command(name)
        || crate::args_wave21::is_command(name)
}

/// Parse the arguments following one of the grouped authoring commands.
pub(crate) fn parse(name: &str, args: &[String]) -> Result<Command, Failure> {
    if crate::args_document_authoring::is_command(name) {
        return crate::args_document_authoring::parse(name, args);
    }
    if crate::args_page_presentation::is_command(name) {
        return crate::args_page_presentation::parse(name, args);
    }
    if crate::args_pdf2_catalog::is_command(name) {
        return crate::args_pdf2_catalog::parse(name, args);
    }
    if crate::args_wave11::is_command(name) {
        return crate::args_wave11::parse(name, args);
    }
    if crate::args_wave12::is_command(name) {
        return crate::args_wave12::parse(name, args);
    }
    if crate::args_wave13::is_command(name) {
        return crate::args_wave13::parse(name, args);
    }
    if crate::args_wave16::is_command(name) {
        return crate::args_wave16::parse(name, args);
    }
    if crate::args_wave17::is_command(name) {
        return crate::args_wave17::parse(name, args);
    }
    if crate::args_wave21::is_command(name) {
        return crate::args_wave21::parse(name, args);
    }
    let command = match name {
        "set-choice" => parse_set_choice(args)?,
        "regenerate-form-appearances" => parse_regenerate_form_appearances(args)?,
        "set-measurement" => parse_set_measurement(args)?,
        "clear-measurement" => parse_clear_page_command(args, "clear-measurement", false)?,
        "set-geospatial" => parse_set_geospatial(args)?,
        "clear-geospatial" => parse_clear_page_command(args, "clear-geospatial", false)?,
        "set-requirements" => parse_set_requirements(args)?,
        "clear-requirements" => parse_clear_requirements(args)?,
        "set-piece-info" => parse_set_piece_info(args)?,
        "clear-piece-info" => parse_clear_page_command(args, "clear-piece-info", true)?,
        "set-named-destinations" => crate::args_named_destinations::parse_set(args)?,
        "clear-named-destinations" => crate::args_named_destinations::parse_clear(args)?,
        other => return Err(Failure::usage(format!("unknown command `{other}`"))),
    };
    Ok(Command::Authoring(command))
}

/// Consume a shared option (`--password`, `--json`, `--out`, and optionally
/// `--page`). Returns whether `at` was advanced.
fn common(
    args: &[String],
    at: &mut usize,
    run: &mut Run,
    out: &mut Option<PathBuf>,
    page: &mut Option<usize>,
    allow_page: bool,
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
        "--page" | "-n" if allow_page => {
            *page = Some(page_value(args, *at, "--page")?);
            *at += 2;
            Ok(true)
        }
        _ => Ok(false),
    }
}

fn unknown_option(option: &str) -> Failure {
    Failure::usage(format!("unknown option `{option}`"))
}

fn set_file(file: &mut Option<PathBuf>, value: &str) -> Result<(), Failure> {
    if file.is_some() {
        return Err(Failure::usage("only one file may be given"));
    }
    *file = Some(PathBuf::from(value));
    Ok(())
}

fn finish_run(run: Run, file: Option<PathBuf>) -> Result<Run, Failure> {
    let file = file.ok_or_else(|| Failure::usage("missing <file>"))?;
    Ok(Run { file, ..run })
}

fn need<T>(value: Option<T>, command: &str, what: &str) -> Result<T, Failure> {
    value.ok_or_else(|| Failure::usage(format!("`{command}` needs {what}")))
}

/// `set-choice` options: field, values (or `--clear`), appearance mode, output.
fn parse_set_choice(args: &[String]) -> Result<AuthoringCommand, Failure> {
    let mut run = Run::default();
    let mut out = None;
    let mut page = None;
    let mut positional = Vec::new();
    let mut need_appearances = None;
    let mut clear = false;
    let mut at = 0;
    while at < args.len() {
        if common(args, &mut at, &mut run, &mut out, &mut page, false)? {
            continue;
        }
        match args[at].as_str() {
            "--need-appearances" => {
                if need_appearances.is_some() {
                    return Err(Failure::usage(
                        "`--need-appearances` and `--no-appearances` cannot be combined",
                    ));
                }
                need_appearances = Some(true);
                at += 1;
            }
            "--no-appearances" => {
                if need_appearances.is_some() {
                    return Err(Failure::usage(
                        "`--need-appearances` and `--no-appearances` cannot be combined",
                    ));
                }
                need_appearances = Some(false);
                at += 1;
            }
            "--clear" => {
                clear = true;
                at += 1;
            }
            option if option.starts_with('-') => return Err(unknown_option(option)),
            value => {
                positional.push(value.to_owned());
                at += 1;
            }
        }
    }
    if positional.len() < 2 {
        return Err(Failure::usage(
            "`set-choice` needs <file> <field> <value>...",
        ));
    }
    let values = positional[2..].to_vec();
    if clear && !values.is_empty() {
        return Err(Failure::usage(
            "`--clear` cannot be combined with selection values",
        ));
    }
    if !clear && values.is_empty() {
        return Err(Failure::usage(
            "`set-choice` needs at least one <value> or `--clear`",
        ));
    }
    let run = finish_run(run, Some(PathBuf::from(&positional[0])))?;
    let out = need(out, "set-choice", "`--out <path>`")?;
    Ok(AuthoringCommand::SetChoice {
        run,
        field: positional[1].clone(),
        values,
        need_appearances,
        out,
    })
}

/// Shared parser for the page-only clear commands.
fn parse_clear_page_command(
    args: &[String],
    command: &str,
    allow_application: bool,
) -> Result<AuthoringCommand, Failure> {
    let mut run = Run::default();
    let mut file = None;
    let mut out = None;
    let mut page = None;
    let mut application = None;
    let mut at = 0;
    while at < args.len() {
        if common(args, &mut at, &mut run, &mut out, &mut page, true)? {
            continue;
        }
        match args[at].as_str() {
            "--application" if allow_application => {
                application = Some(value(args, at)?.to_owned());
                at += 2;
            }
            option if option.starts_with('-') => return Err(unknown_option(option)),
            value => {
                set_file(&mut file, value)?;
                at += 1;
            }
        }
    }
    let run = finish_run(run, file)?;
    let page = need(page, command, "`--page <n>`")?;
    let out = need(out, command, "`--out <path>`")?;
    Ok(if allow_application {
        AuthoringCommand::ClearPieceInfo {
            run,
            page,
            application,
            out,
        }
    } else if command == "clear-measurement" {
        AuthoringCommand::ClearMeasurement { run, page, out }
    } else {
        AuthoringCommand::ClearGeospatial { run, page, out }
    })
}

/// `regenerate-form-appearances` options: the file, output, password and json.
fn parse_regenerate_form_appearances(args: &[String]) -> Result<AuthoringCommand, Failure> {
    let mut run = Run::default();
    let mut file = None;
    let mut out = None;
    let mut page = None;
    let mut at = 0;
    while at < args.len() {
        if common(args, &mut at, &mut run, &mut out, &mut page, false)? {
            continue;
        }
        match args[at].as_str() {
            option if option.starts_with('-') => return Err(unknown_option(option)),
            value => {
                set_file(&mut file, value)?;
                at += 1;
            }
        }
    }
    let run = finish_run(run, file)?;
    let out = need(out, "regenerate-form-appearances", "`--out <path>`")?;
    Ok(AuthoringCommand::RegenerateFormAppearances { run, out })
}

/// Shared parser for commands taking a page, one JSON/input path option and
/// `--out`.
fn parse_set_page_file(
    args: &[String],
    command: &str,
    option: &str,
) -> Result<(Run, usize, PathBuf, PathBuf), Failure> {
    let mut run = Run::default();
    let mut file = None;
    let mut out = None;
    let mut page = None;
    let mut input = None;
    let mut at = 0;
    while at < args.len() {
        if common(args, &mut at, &mut run, &mut out, &mut page, true)? {
            continue;
        }
        if args[at] == option {
            input = Some(PathBuf::from(value(args, at)?));
            at += 2;
        } else if args[at].starts_with('-') {
            return Err(unknown_option(&args[at]));
        } else {
            set_file(&mut file, &args[at])?;
            at += 1;
        }
    }
    let run = finish_run(run, file)?;
    let page = need(page, command, "`--page <n>`")?;
    let input = need(input, command, &format!("`{option} <json-file>`"))?;
    let out = need(out, command, "`--out <path>`")?;
    Ok((run, page, input, out))
}

/// `set-measurement` options: page, measure JSON file and output.
fn parse_set_measurement(args: &[String]) -> Result<AuthoringCommand, Failure> {
    let (run, page, measure, out) = parse_set_page_file(args, "set-measurement", "--measure")?;
    Ok(AuthoringCommand::SetMeasurement {
        run,
        page,
        measure,
        out,
    })
}

/// `set-geospatial` options: page, geospatial JSON file and output.
fn parse_set_geospatial(args: &[String]) -> Result<AuthoringCommand, Failure> {
    let (run, page, geospatial, out) = parse_set_page_file(args, "set-geospatial", "--geospatial")?;
    Ok(AuthoringCommand::SetGeospatial {
        run,
        page,
        geospatial,
        out,
    })
}

/// `set-requirements` options: requirements JSON file and output.
fn parse_set_requirements(args: &[String]) -> Result<AuthoringCommand, Failure> {
    let mut run = Run::default();
    let mut file = None;
    let mut out = None;
    let mut page = None;
    let mut requirements = None;
    let mut at = 0;
    while at < args.len() {
        if common(args, &mut at, &mut run, &mut out, &mut page, false)? {
            continue;
        }
        match args[at].as_str() {
            "--requirements" => {
                requirements = Some(PathBuf::from(value(args, at)?));
                at += 2;
            }
            option if option.starts_with('-') => return Err(unknown_option(option)),
            value => {
                set_file(&mut file, value)?;
                at += 1;
            }
        }
    }
    let run = finish_run(run, file)?;
    let requirements = need(
        requirements,
        "set-requirements",
        "`--requirements <json-file>`",
    )?;
    let out = need(out, "set-requirements", "`--out <path>`")?;
    Ok(AuthoringCommand::SetRequirements {
        run,
        requirements,
        out,
    })
}

/// `clear-requirements` options: the file and output.
fn parse_clear_requirements(args: &[String]) -> Result<AuthoringCommand, Failure> {
    let mut run = Run::default();
    let mut file = None;
    let mut out = None;
    let mut page = None;
    let mut at = 0;
    while at < args.len() {
        if common(args, &mut at, &mut run, &mut out, &mut page, false)? {
            continue;
        }
        match args[at].as_str() {
            option if option.starts_with('-') => return Err(unknown_option(option)),
            value => {
                set_file(&mut file, value)?;
                at += 1;
            }
        }
    }
    let run = finish_run(run, file)?;
    let out = need(out, "clear-requirements", "`--out <path>`")?;
    Ok(AuthoringCommand::ClearRequirements { run, out })
}

/// `set-piece-info` options: page, application, data file, output.
fn parse_set_piece_info(args: &[String]) -> Result<AuthoringCommand, Failure> {
    let mut run = Run::default();
    let mut file = None;
    let mut out = None;
    let mut page = None;
    let mut application = None;
    let mut data_file = None;
    let mut last_modified = None;
    let mut at = 0;
    while at < args.len() {
        if common(args, &mut at, &mut run, &mut out, &mut page, true)? {
            continue;
        }
        match args[at].as_str() {
            "--application" => {
                application = Some(value(args, at)?.to_owned());
                at += 2;
            }
            "--data-file" => {
                data_file = Some(PathBuf::from(value(args, at)?));
                at += 2;
            }
            "--last-modified" => {
                last_modified = Some(value(args, at)?.to_owned());
                at += 2;
            }
            option if option.starts_with('-') => return Err(unknown_option(option)),
            value => {
                set_file(&mut file, value)?;
                at += 1;
            }
        }
    }
    let run = finish_run(run, file)?;
    let page = need(page, "set-piece-info", "`--page <n>`")?;
    let application = need(application, "set-piece-info", "`--application <name>`")?;
    let data_file = need(data_file, "set-piece-info", "`--data-file <path>`")?;
    let out = need(out, "set-piece-info", "`--out <path>`")?;
    Ok(AuthoringCommand::SetPieceInfo {
        run,
        page,
        application,
        data_file,
        last_modified,
        out,
    })
}
