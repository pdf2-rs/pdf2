//! Command-line parsers for wave 12 authoring: field `/AA` actions, `/CO`
//! calculation order, widget `/MK` appearance characteristics and the
//! optional content default configuration.

use std::path::PathBuf;

use crate::args::{Command, Failure, Run, value};
use crate::authoring_command::AuthoringCommand;

const NAMES: &[&str] = &[
    "set-field-actions",
    "clear-field-actions",
    "set-form-calculation-order",
    "clear-form-calculation-order",
    "set-field-appearance",
    "clear-field-appearance",
    "set-optional-content-default",
];

/// Whether `name` is one of the wave 12 authoring commands.
pub(crate) fn is_command(name: &str) -> bool {
    NAMES.contains(&name)
}

struct Parsed {
    run: Run,
    out: Option<PathBuf>,
    widget: Option<usize>,
    actions: Option<PathBuf>,
    fields: Option<PathBuf>,
    appearance: Option<PathBuf>,
    configuration: Option<PathBuf>,
    positional: Vec<String>,
}

fn positive(text: &str, option: &str) -> Result<usize, Failure> {
    let number: usize = text
        .parse()
        .map_err(|_| Failure::usage(format!("`{option}` needs a number, got `{text}`")))?;
    if number == 0 {
        return Err(Failure::usage(format!("`{option}` counts from 1")));
    }
    Ok(number)
}

fn parse_options(args: &[String]) -> Result<Parsed, Failure> {
    let mut parsed = Parsed {
        run: Run::default(),
        out: None,
        widget: None,
        actions: None,
        fields: None,
        appearance: None,
        configuration: None,
        positional: Vec::new(),
    };
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--password" | "-p" => {
                parsed.run.password = value(args, index)?.as_bytes().to_vec();
                index += 2;
            }
            "--json" => {
                parsed.run.json = true;
                index += 1;
            }
            "--out" => {
                parsed.out = Some(PathBuf::from(value(args, index)?));
                index += 2;
            }
            "--widget" => {
                parsed.widget = Some(positive(value(args, index)?, "--widget")?);
                index += 2;
            }
            "--actions" => {
                parsed.actions = Some(PathBuf::from(value(args, index)?));
                index += 2;
            }
            "--fields" => {
                parsed.fields = Some(PathBuf::from(value(args, index)?));
                index += 2;
            }
            "--appearance" => {
                parsed.appearance = Some(PathBuf::from(value(args, index)?));
                index += 2;
            }
            "--configuration" => {
                parsed.configuration = Some(PathBuf::from(value(args, index)?));
                index += 2;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            other => {
                parsed.positional.push(other.to_owned());
                index += 1;
            }
        }
    }
    Ok(parsed)
}

fn take_file(parsed: &mut Parsed, command: &str) -> Result<(), Failure> {
    if parsed.positional.is_empty() {
        return Err(Failure::usage(format!("`{command}` needs <file>")));
    }
    parsed.run.file = PathBuf::from(parsed.positional.remove(0));
    Ok(())
}

fn take_field(parsed: &mut Parsed, command: &str) -> Result<String, Failure> {
    if parsed.positional.len() != 1 {
        return Err(Failure::usage(format!("`{command}` needs <file> <field>")));
    }
    Ok(parsed.positional.remove(0))
}

fn refuse_extra(parsed: &Parsed, command: &str) -> Result<(), Failure> {
    if !parsed.positional.is_empty() {
        return Err(Failure::usage(format!(
            "`{command}` takes only one positional argument"
        )));
    }
    Ok(())
}

fn require_out(parsed: &Parsed, command: &str) -> Result<PathBuf, Failure> {
    parsed
        .out
        .clone()
        .ok_or_else(|| Failure::usage(format!("`{command}` needs `--out <path>`")))
}

fn need_file(value: Option<PathBuf>, option: &str, command: &str) -> Result<PathBuf, Failure> {
    value.ok_or_else(|| Failure::usage(format!("`{command}` needs `{option} <json-file>`")))
}

/// Parse the arguments following one of the wave 12 authoring commands.
pub(crate) fn parse(name: &str, args: &[String]) -> Result<Command, Failure> {
    let mut parsed = parse_options(args)?;
    let out = require_out(&parsed, name)?;
    let command = match name {
        "set-field-actions" => {
            take_file(&mut parsed, name)?;
            let field = take_field(&mut parsed, name)?;
            let actions = need_file(parsed.actions, "--actions", name)?;
            AuthoringCommand::SetFieldActions {
                run: parsed.run,
                field,
                actions,
                out,
            }
        }
        "clear-field-actions" => {
            take_file(&mut parsed, name)?;
            let field = take_field(&mut parsed, name)?;
            AuthoringCommand::ClearFieldActions {
                run: parsed.run,
                field,
                out,
            }
        }
        "set-form-calculation-order" => {
            take_file(&mut parsed, name)?;
            refuse_extra(&parsed, name)?;
            let fields = need_file(parsed.fields, "--fields", name)?;
            AuthoringCommand::SetFormCalculationOrder {
                run: parsed.run,
                fields,
                out,
            }
        }
        "clear-form-calculation-order" => {
            take_file(&mut parsed, name)?;
            refuse_extra(&parsed, name)?;
            AuthoringCommand::ClearFormCalculationOrder {
                run: parsed.run,
                out,
            }
        }
        "set-field-appearance" => {
            take_file(&mut parsed, name)?;
            let field = take_field(&mut parsed, name)?;
            let widget = parsed
                .widget
                .ok_or_else(|| Failure::usage(format!("`{name}` needs `--widget <n>`")))?
                - 1;
            let appearance = need_file(parsed.appearance, "--appearance", name)?;
            AuthoringCommand::SetFieldAppearance {
                run: parsed.run,
                field,
                widget,
                appearance,
                out,
            }
        }
        "clear-field-appearance" => {
            take_file(&mut parsed, name)?;
            let field = take_field(&mut parsed, name)?;
            let widget = parsed
                .widget
                .ok_or_else(|| Failure::usage(format!("`{name}` needs `--widget <n>`")))?
                - 1;
            AuthoringCommand::ClearFieldAppearance {
                run: parsed.run,
                field,
                widget,
                out,
            }
        }
        "set-optional-content-default" => {
            take_file(&mut parsed, name)?;
            refuse_extra(&parsed, name)?;
            let configuration = need_file(parsed.configuration, "--configuration", name)?;
            AuthoringCommand::SetOptionalContentDefault {
                run: parsed.run,
                configuration,
                out,
            }
        }
        other => return Err(Failure::usage(format!("unknown command `{other}`"))),
    };
    Ok(Command::Authoring(command))
}
