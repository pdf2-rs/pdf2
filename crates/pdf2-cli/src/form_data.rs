//! `export-form-data` and `import-form-data`: form values at the command line.
//!
//! The default JSON shape is the stable one documented on [`pdf2::FormData`]:
//! `{"fields":[{"name","kind","value","values","default","choices"}]}`;
//! `--format fdf` uses the library's bounded FDF subset instead. Import reuses
//! the library's atomic [`MutableDocument::import_form_data`] transaction, so a
//! refusal writes no output file.

use std::path::{Path, PathBuf};

use pdf2::{ChoiceOption, FieldKind, FormData, FormDataField, MutableDocument};

use crate::args::{Failure, Run};
use crate::commands::{at, display, open, option_json, path_text};
use crate::json;
use crate::json_parse::{self, Value};
use crate::outlines_edit::{object_fields, string_field};
use crate::term;

/// Largest field list or choice array accepted from one JSON document.
const MAX_ENTRIES: usize = 65_536;
/// Largest `/Opt` choice list or selected-value list on one field.
const MAX_OPTIONS: usize = 4096;

/// The serialization selected by `--format`; JSON is the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Format {
    Json,
    Fdf,
}

impl Format {
    fn parse(text: &str) -> Result<Self, Failure> {
        match text {
            "json" => Ok(Self::Json),
            "fdf" => Ok(Self::Fdf),
            other => Err(Failure::usage(format!(
                "unknown format `{other}` (expected json or fdf)"
            ))),
        }
    }
}

/// Whether `name` is one of this module's commands.
pub(crate) fn is_command(name: &str) -> bool {
    matches!(name, "export-form-data" | "import-form-data")
}

/// Parse and run `arguments`, whose first item is the command name.
pub(crate) fn run(arguments: &[String]) -> Result<(), Failure> {
    let name = arguments
        .first()
        .map(String::as_str)
        .ok_or_else(|| Failure::usage("missing command"))?;
    let rest = &arguments[1..];
    match name {
        "export-form-data" => export(rest),
        "import-form-data" => import(rest),
        other => Err(Failure::usage(format!("unknown command `{other}`"))),
    }
}

fn value(args: &[String], at: usize) -> Result<&str, Failure> {
    args.get(at + 1)
        .map(String::as_str)
        .ok_or_else(|| Failure::usage(format!("`{}` needs a value", args[at])))
}

fn export(args: &[String]) -> Result<(), Failure> {
    let mut run = Run::default();
    let mut file: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut format = Format::Json;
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
            "--json" => {
                run.json = true;
                index += 1;
            }
            "--format" => {
                format = Format::parse(value(args, index)?)?;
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
    if format == Format::Fdf && out.is_none() {
        return Err(Failure::usage(
            "`export-form-data --format fdf` needs `--out <path>`",
        ));
    }
    let document = open(&run)?;
    let data = document.form_data().map_err(|error| at(&run, error))?;
    if format == Format::Fdf {
        let bytes = data.to_fdf().map_err(|error| at(&run, error))?;
        let out = out.expect("checked above");
        std::fs::write(&out, bytes).map_err(|error| {
            Failure::input(format!("{}: {}: {error}", display(&run), path_text(&out)))
        })?;
        if run.json {
            println!(
                "{{\"file\":{},\"out\":{},\"fields\":{}}}",
                json::string(&display(&run)),
                json::string(&path_text(&out)),
                data.fields.len()
            );
        } else {
            println!(
                "wrote {}: {} form fields",
                path_text(&out),
                data.fields.len()
            );
        }
        return Ok(());
    }
    let rendered = to_json(&data);
    if let Some(out) = out {
        std::fs::write(&out, format!("{rendered}\n")).map_err(|error| {
            Failure::input(format!("{}: {}: {error}", display(&run), path_text(&out)))
        })?;
        if run.json {
            println!(
                "{{\"file\":{},\"out\":{},\"fields\":{}}}",
                json::string(&display(&run)),
                json::string(&path_text(&out)),
                data.fields.len()
            );
        } else {
            println!(
                "wrote {}: {} form fields",
                path_text(&out),
                data.fields.len()
            );
        }
    } else if run.json {
        println!("{rendered}");
    } else {
        for field in &data.fields {
            let value = field.value.as_deref().unwrap_or("-");
            let default = field.default.as_deref().unwrap_or("-");
            println!(
                "{}: {} value {} default {}",
                term::safe(&field.name),
                field.kind.as_name(),
                term::safe(value),
                term::safe(default)
            );
        }
    }
    Ok(())
}

fn import(args: &[String]) -> Result<(), Failure> {
    let mut run = Run::default();
    let mut positional: Vec<String> = Vec::new();
    let mut out: Option<PathBuf> = None;
    let mut need_appearances = None;
    let mut format = Format::Json;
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
            "--json" => {
                run.json = true;
                index += 1;
            }
            "--format" => {
                format = Format::parse(value(args, index)?)?;
                index += 2;
            }
            "--need-appearances" => {
                if need_appearances.is_some() {
                    return Err(Failure::usage(
                        "`--need-appearances` and `--no-appearances` cannot be combined",
                    ));
                }
                need_appearances = Some(true);
                index += 1;
            }
            "--no-appearances" => {
                if need_appearances.is_some() {
                    return Err(Failure::usage(
                        "`--need-appearances` and `--no-appearances` cannot be combined",
                    ));
                }
                need_appearances = Some(false);
                index += 1;
            }
            option if option.starts_with('-') => {
                return Err(Failure::usage(format!("unknown option `{option}`")));
            }
            value => {
                positional.push(value.to_owned());
                index += 1;
            }
        }
    }
    if positional.len() != 2 {
        return Err(Failure::usage(
            "`import-form-data` needs <file> <data-file>",
        ));
    }
    run.file = PathBuf::from(&positional[0]);
    let data_path = Path::new(&positional[1]);
    let out = out.ok_or_else(|| Failure::usage("`import-form-data` needs `--out <path>`"))?;
    let data = read_data(data_path, format)?;
    let mut edit = MutableDocument::new(open(&run)?);
    edit.import_form_data_with_need_appearances(&data, need_appearances)
        .map_err(|error| at(&run, error))?;
    let saved = edit.save_incremental().map_err(|error| at(&run, error))?;
    std::fs::write(&out, saved).map_err(|error| {
        Failure::input(format!("{}: {}: {error}", display(&run), path_text(&out)))
    })?;
    if run.json {
        let need = match need_appearances {
            Some(true) => "true",
            Some(false) => "false",
            None => "null",
        };
        println!(
            "{{\"file\":{},\"out\":{},\"fields\":{},\"needAppearances\":{need}}}",
            json::string(&display(&run)),
            json::string(&path_text(&out)),
            data.fields.len()
        );
    } else {
        println!(
            "wrote {}: {} form fields imported",
            path_text(&out),
            data.fields.len()
        );
    }
    Ok(())
}

fn read_data(path: &Path, format: Format) -> Result<FormData, Failure> {
    let bytes = json_parse::read_bounded(path)
        .map_err(|error| Failure::input(format!("{}: {error}", path_text(path))))?;
    let context =
        |error: &dyn std::fmt::Display| Failure::input(format!("{}: {error}", path_text(path)));
    match format {
        Format::Json => {
            let value = json_parse::parse(&bytes).map_err(|error| context(&error))?;
            from_json(&value).map_err(|error| context(&error))
        }
        Format::Fdf => FormData::from_fdf(&bytes).map_err(|error| context(&error)),
    }
}

/// Render exported form data in the stable JSON shape.
pub(crate) fn to_json(data: &FormData) -> String {
    let fields: Vec<String> = data.fields.iter().map(field_json).collect();
    format!("{{\"fields\":[{}]}}", fields.join(","))
}

fn field_json(field: &FormDataField) -> String {
    let values: Vec<String> = field
        .values
        .iter()
        .map(|value| json::string(value))
        .collect();
    let choices: Vec<String> = field
        .choices
        .iter()
        .map(|choice| {
            format!(
                "{{\"export\":{},\"display\":{}}}",
                json::string(&choice.export),
                json::string(&choice.display)
            )
        })
        .collect();
    format!(
        "{{\"name\":{},\"kind\":{},\"value\":{},\"values\":[{}],\"default\":{},\"choices\":[{}]}}",
        json::string(&field.name),
        json::string(field.kind.as_name()),
        option_json(field.value.as_deref()),
        values.join(","),
        option_json(field.default.as_deref()),
        choices.join(","),
    )
}

/// Parse the stable JSON shape into [`FormData`].
pub(crate) fn from_json(value: &Value) -> Result<FormData, String> {
    let path = "form data";
    let fields = object_fields(value, path)?;
    let mut list = None;
    for (key, value) in fields {
        match key.as_str() {
            "fields" => list = Some(value),
            other => return Err(format!("{path}: unknown field `{other}`")),
        }
    }
    let Some(value) = list else {
        return Err(format!("{path}: missing `fields`"));
    };
    let Value::Array(items) = value else {
        return Err(format!("{path}: `fields` must be an array"));
    };
    if items.len() > MAX_ENTRIES {
        return Err(format!(
            "{path}: too many entries in `fields` ({} > {MAX_ENTRIES})",
            items.len()
        ));
    }
    let mut out = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        out.push(field_from_json(item, &format!("field {}", index + 1))?);
    }
    Ok(FormData { fields: out })
}

fn field_from_json(value: &Value, path: &str) -> Result<FormDataField, String> {
    let fields = object_fields(value, path)?;
    let mut name = None;
    let mut kind = None;
    let mut field_value = None;
    let mut values = Vec::new();
    let mut default = None;
    let mut choices = Vec::new();
    for (key, value) in fields {
        match key.as_str() {
            "name" => name = Some(string_field(value, path, "name")?.to_owned()),
            "kind" => kind = Some(parse_kind(string_field(value, path, "kind")?, path)?),
            "value" => field_value = nullable_string(value, path, "value")?,
            "values" => values = string_list(value, path, "values", MAX_OPTIONS)?,
            "default" => default = nullable_string(value, path, "default")?,
            "choices" => choices = choice_list(value, path, "choices")?,
            other => return Err(format!("{path}: unknown field `{other}`")),
        }
    }
    let name = name.ok_or_else(|| format!("{path}: missing `name`"))?;
    let kind = kind.ok_or_else(|| format!("{path}: missing `kind`"))?;
    Ok(FormDataField {
        name,
        kind,
        value: field_value,
        values,
        default,
        choices,
    })
}

fn parse_kind(text: &str, path: &str) -> Result<FieldKind, String> {
    match text {
        "Tx" => Ok(FieldKind::Text),
        "Btn" => Ok(FieldKind::Button),
        "Ch" => Ok(FieldKind::Choice),
        "Sig" => Ok(FieldKind::Signature),
        other => Err(format!(
            "{path}: unknown kind `{other}` (expected Tx, Btn, Ch or Sig)"
        )),
    }
}

fn nullable_string(value: &Value, path: &str, name: &str) -> Result<Option<String>, String> {
    match value {
        Value::Null => Ok(None),
        Value::String(text) => Ok(Some(text.clone())),
        _ => Err(format!("{path}: `{name}` must be a string or null")),
    }
}

fn string_list(value: &Value, path: &str, name: &str, limit: usize) -> Result<Vec<String>, String> {
    let Value::Array(items) = value else {
        return Err(format!("{path}: `{name}` must be an array of strings"));
    };
    if items.len() > limit {
        return Err(format!(
            "{path}: too many entries in `{name}` ({} > {limit})",
            items.len()
        ));
    }
    items
        .iter()
        .map(|item| match item {
            Value::String(text) => Ok(text.clone()),
            _ => Err(format!("{path}: `{name}` must be an array of strings")),
        })
        .collect()
}

fn choice_list(value: &Value, path: &str, name: &str) -> Result<Vec<ChoiceOption>, String> {
    let Value::Array(items) = value else {
        return Err(format!("{path}: `{name}` must be an array of objects"));
    };
    if items.len() > MAX_OPTIONS {
        return Err(format!(
            "{path}: too many entries in `{name}` ({} > {MAX_OPTIONS})",
            items.len()
        ));
    }
    let mut choices = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let choice_path = format!("{path} > {name}[{index}]");
        let fields = object_fields(item, &choice_path)?;
        let mut export = None;
        let mut display = None;
        for (key, value) in fields {
            match key.as_str() {
                "export" => export = Some(string_field(value, &choice_path, "export")?.to_owned()),
                "display" => {
                    display = Some(string_field(value, &choice_path, "display")?.to_owned())
                }
                other => return Err(format!("{choice_path}: unknown field `{other}`")),
            }
        }
        let export = export.ok_or_else(|| format!("{choice_path}: missing `export`"))?;
        let display = display.ok_or_else(|| format!("{choice_path}: missing `display`"))?;
        choices.push(ChoiceOption { export, display });
    }
    Ok(choices)
}
