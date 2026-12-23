//! JSON shapes for wave 13 form-field creation commands.

use pdf2::{
    CheckboxFieldSpec, ChoiceFieldSpec, ChoiceOption, RadioGroupSpec, RadioOption, Rect,
    TextFieldSpec,
};

use crate::authoring_wave11_json::{check_keys, field_value, optional_string};
use crate::json_parse::Value;
use crate::outlines_edit::{object_fields, string_field};

const MAX_ENTRIES: usize = 4096;

fn required_string(fields: &[(String, Value)], key: &str, path: &str) -> Result<String, String> {
    let item = field_value(fields, key).ok_or_else(|| format!("{path}: missing `{key}`"))?;
    string_field(item, path, key).map(str::to_owned)
}

fn bool_value(
    fields: &[(String, Value)],
    key: &str,
    default: bool,
    path: &str,
) -> Result<bool, String> {
    match field_value(fields, key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(flag)) => Ok(*flag),
        Some(_) => Err(format!("{path}: `{key}` must be true or false")),
    }
}

fn rect_value(value: &Value, path: &str) -> Result<Rect, String> {
    let items = match value {
        Value::Array(items) if items.len() == 4 => items,
        _ => return Err(format!("{path}: `rect` must be an array of four numbers")),
    };
    let mut numbers = [0.0_f64; 4];
    for (index, slot) in numbers.iter_mut().enumerate() {
        *slot = match &items[index] {
            Value::Number(number) if number.is_finite() => *number,
            _ => return Err(format!("{path}: `rect` must be four finite numbers")),
        };
    }
    Ok(Rect::new(numbers[0], numbers[1], numbers[2], numbers[3]))
}

fn rect_field(fields: &[(String, Value)], path: &str) -> Result<Rect, String> {
    let item = field_value(fields, "rect").ok_or_else(|| format!("{path}: missing `rect`"))?;
    rect_value(item, path)
}

fn optional_integer(
    fields: &[(String, Value)],
    key: &str,
    path: &str,
) -> Result<Option<i64>, String> {
    match field_value(fields, key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(number))
            if number.is_finite()
                && number.fract() == 0.0
                && *number >= i64::MIN as f64
                && *number <= i64::MAX as f64 =>
        {
            Ok(Some(*number as i64))
        }
        Some(_) => Err(format!("{path}: `{key}` must be an integer or null")),
    }
}

/// Convert a text field spec JSON object.
pub(crate) fn text_field(value: &Value) -> Result<(Rect, TextFieldSpec), String> {
    let path = "textField";
    let fields = object_fields(value, path)?;
    check_keys(
        fields,
        &[
            "name",
            "rect",
            "value",
            "tooltip",
            "multiline",
            "password",
            "readOnly",
            "required",
            "maxLength",
            "defaultAppearance",
        ],
        path,
    )?;
    let rect = rect_field(fields, path)?;
    Ok((
        rect,
        TextFieldSpec {
            name: required_string(fields, "name", path)?,
            value: optional_string(fields, "value", path)?,
            tooltip: optional_string(fields, "tooltip", path)?,
            multiline: bool_value(fields, "multiline", false, path)?,
            password: bool_value(fields, "password", false, path)?,
            read_only: bool_value(fields, "readOnly", false, path)?,
            required: bool_value(fields, "required", false, path)?,
            max_length: optional_integer(fields, "maxLength", path)?,
            default_appearance: optional_string(fields, "defaultAppearance", path)?,
        },
    ))
}

/// Convert a checkbox field spec JSON object.
pub(crate) fn checkbox_field(value: &Value) -> Result<(Rect, CheckboxFieldSpec), String> {
    let path = "checkboxField";
    let fields = object_fields(value, path)?;
    check_keys(
        fields,
        &[
            "name",
            "rect",
            "exportValue",
            "checked",
            "tooltip",
            "readOnly",
            "required",
        ],
        path,
    )?;
    let spec = CheckboxFieldSpec {
        name: required_string(fields, "name", path)?,
        export_value: optional_string(fields, "exportValue", path)?
            .unwrap_or_else(|| "Yes".to_owned()),
        checked: bool_value(fields, "checked", false, path)?,
        tooltip: optional_string(fields, "tooltip", path)?,
        read_only: bool_value(fields, "readOnly", false, path)?,
        required: bool_value(fields, "required", false, path)?,
    };
    let rect = rect_field(fields, path)?;
    Ok((rect, spec))
}

fn options_value(fields: &[(String, Value)], path: &str) -> Result<Vec<ChoiceOption>, String> {
    let items = match field_value(fields, "options") {
        Some(Value::Array(items)) => items,
        None => return Err(format!("{path}: missing `options`")),
        Some(_) => return Err(format!("{path}: `options` must be an array")),
    };
    if items.len() > MAX_ENTRIES {
        return Err(format!("{path}: too many options"));
    }
    let mut options = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let item_path = format!("{path}.options[{index}]");
        match item {
            Value::String(text) => options.push(ChoiceOption {
                export: text.clone(),
                display: text.clone(),
            }),
            Value::Object(entries) => {
                let entries: Vec<(String, Value)> = entries.clone();
                check_keys(&entries, &["export", "display"], &item_path)?;
                let export = required_string(&entries, "export", &item_path)?;
                let display = optional_string(&entries, "display", &item_path)?
                    .unwrap_or_else(|| export.clone());
                options.push(ChoiceOption { export, display });
            }
            _ => {
                return Err(format!(
                    "{item_path}: an option must be a string or an object"
                ));
            }
        }
    }
    Ok(options)
}

/// Convert a choice field spec JSON object.
pub(crate) fn choice_field(value: &Value) -> Result<(Rect, ChoiceFieldSpec), String> {
    let path = "choiceField";
    let fields = object_fields(value, path)?;
    check_keys(
        fields,
        &[
            "name",
            "rect",
            "options",
            "selected",
            "combo",
            "multiSelect",
            "editable",
            "tooltip",
            "readOnly",
            "required",
            "defaultAppearance",
        ],
        path,
    )?;
    let selected = match field_value(fields, "selected") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => {
            if items.len() > MAX_ENTRIES {
                return Err(format!("{path}: too many selected values"));
            }
            let mut out = Vec::with_capacity(items.len());
            for (index, item) in items.iter().enumerate() {
                out.push(string_field(item, path, &format!("selected[{index}]"))?.to_owned());
            }
            out
        }
        Some(_) => return Err(format!("{path}: `selected` must be an array")),
    };
    let spec = ChoiceFieldSpec {
        name: required_string(fields, "name", path)?,
        options: options_value(fields, path)?,
        selected,
        combo: bool_value(fields, "combo", false, path)?,
        multi_select: bool_value(fields, "multiSelect", false, path)?,
        editable: bool_value(fields, "editable", false, path)?,
        tooltip: optional_string(fields, "tooltip", path)?,
        read_only: bool_value(fields, "readOnly", false, path)?,
        required: bool_value(fields, "required", false, path)?,
        default_appearance: optional_string(fields, "defaultAppearance", path)?,
    };
    let rect = rect_field(fields, path)?;
    Ok((rect, spec))
}

/// Convert a radio group spec JSON object.
pub(crate) fn radio_group(value: &Value) -> Result<RadioGroupSpec, String> {
    let path = "radioGroup";
    let fields = object_fields(value, path)?;
    check_keys(
        fields,
        &[
            "name", "options", "selected", "tooltip", "readOnly", "required",
        ],
        path,
    )?;
    let items = match field_value(fields, "options") {
        Some(Value::Array(items)) => items,
        None => return Err(format!("{path}: missing `options`")),
        Some(_) => return Err(format!("{path}: `options` must be an array")),
    };
    if items.len() > MAX_ENTRIES {
        return Err(format!("{path}: too many options"));
    }
    let mut options = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let item_path = format!("{path}.options[{index}]");
        let entries = object_fields(item, &item_path)?;
        check_keys(entries, &["rect", "exportValue"], &item_path)?;
        options.push(RadioOption {
            rect: rect_field(entries, &item_path)?,
            export_value: required_string(entries, "exportValue", &item_path)?,
        });
    }
    Ok(RadioGroupSpec {
        name: required_string(fields, "name", path)?,
        options,
        selected: optional_string(fields, "selected", path)?,
        tooltip: optional_string(fields, "tooltip", path)?,
        read_only: bool_value(fields, "readOnly", false, path)?,
        required: bool_value(fields, "required", false, path)?,
    })
}
