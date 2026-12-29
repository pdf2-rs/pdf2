//! JSON shapes for the wave 22 authoring commands.

use pdf2::{FreeTextProperties, Geospatial, Measurement, PushButtonSpec, Rect, RedactProperties};

use crate::authoring_wave11_json::{check_keys, field_value, optional_string};
use crate::json_parse::Value;
use crate::outlines_edit::{object_fields, string_field};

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

fn rect_field(fields: &[(String, Value)], path: &str) -> Result<Rect, String> {
    let item = field_value(fields, "rect").ok_or_else(|| format!("{path}: missing `rect`"))?;
    let items = match item {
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

fn number4(value: &Value, path: &str) -> Result<[f64; 4], String> {
    let items = match value {
        Value::Array(items) if items.len() == 4 => items,
        _ => return Err(format!("{path} must be an array of four numbers")),
    };
    let mut numbers = [0.0_f64; 4];
    for (index, slot) in numbers.iter_mut().enumerate() {
        *slot = match &items[index] {
            Value::Number(number) if number.is_finite() => *number,
            _ => return Err(format!("{path} must contain four finite numbers")),
        };
    }
    Ok(numbers)
}

pub(crate) fn push_button(value: &Value) -> Result<(Rect, PushButtonSpec), String> {
    let path = "pushButton";
    let fields = object_fields(value, path)?;
    check_keys(
        fields,
        &["name", "rect", "caption", "tooltip", "readOnly", "required"],
        path,
    )?;
    let rect = rect_field(fields, path)?;
    Ok((
        rect,
        PushButtonSpec {
            name: required_string(fields, "name", path)?,
            caption: optional_string(fields, "caption", path)?,
            tooltip: optional_string(fields, "tooltip", path)?,
            read_only: bool_value(fields, "readOnly", false, path)?,
            required: bool_value(fields, "required", false, path)?,
        },
    ))
}

/// Optional null-able string field: None when absent, Some(None) when null.
pub(crate) struct FormDefaults {
    pub default_appearance: Option<Option<String>>,
    pub quadding: Option<Option<i64>>,
}

pub(crate) fn form_defaults(value: &Value) -> Result<FormDefaults, String> {
    let path = "formDefaults";
    let fields = object_fields(value, path)?;
    check_keys(fields, &["defaultAppearance", "quadding"], path)?;
    let default_appearance = match field_value(fields, "defaultAppearance") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(Value::String(text)) => Some(Some(text.clone())),
        Some(_) => {
            return Err(format!(
                "{path}: `defaultAppearance` must be a string or null"
            ));
        }
    };
    let quadding = match field_value(fields, "quadding") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(Value::Number(number))
            if number.is_finite() && number.fract() == 0.0 && (0.0..=2.0).contains(number) =>
        {
            Some(Some(*number as i64))
        }
        Some(_) => return Err(format!("{path}: `quadding` must be 0, 1, 2 or null")),
    };
    if default_appearance.is_none() && quadding.is_none() {
        return Err(format!(
            "{path}: at least one of `defaultAppearance` or `quadding` is required"
        ));
    }
    Ok(FormDefaults {
        default_appearance,
        quadding,
    })
}

/// Optional null-able annotation-detail fields.
pub(crate) struct AnnotationDetails {
    pub rect_differences: Option<Option<[f64; 4]>>,
    pub free_text: Option<Option<FreeTextProperties>>,
    pub redact: Option<Option<RedactProperties>>,
    pub measure: Option<Option<Measurement>>,
    pub geospatial: Option<Option<Geospatial>>,
}

fn free_text_properties(value: &Value) -> Result<FreeTextProperties, String> {
    let path = "freeText";
    let fields = object_fields(value, path)?;
    check_keys(
        fields,
        &["defaultAppearance", "quadding", "intent", "callout"],
        path,
    )?;
    let quadding = match field_value(fields, "quadding") {
        None | Some(Value::Null) => None,
        Some(Value::Number(number))
            if number.is_finite() && number.fract() == 0.0 && (0.0..=2.0).contains(number) =>
        {
            Some(*number as i64)
        }
        Some(_) => return Err(format!("{path}: `quadding` must be 0, 1, 2 or null")),
    };
    let callout = match field_value(fields, "callout") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) => {
            if items.len() % 2 != 0 || items.len() > 8192 {
                return Err(format!(
                    "{path}: `callout` must be an even number of finite coordinates"
                ));
            }
            let mut points = Vec::with_capacity(items.len() / 2);
            for pair in items.as_chunks::<2>().0 {
                let x = match &pair[0] {
                    Value::Number(number) if number.is_finite() => *number,
                    _ => return Err(format!("{path}: `callout` coordinates must be finite")),
                };
                let y = match &pair[1] {
                    Value::Number(number) if number.is_finite() => *number,
                    _ => return Err(format!("{path}: `callout` coordinates must be finite")),
                };
                points.push((x, y));
            }
            points
        }
        Some(_) => return Err(format!("{path}: `callout` must be an array or null")),
    };
    Ok(FreeTextProperties {
        default_appearance: optional_string(fields, "defaultAppearance", path)?,
        quadding,
        intent: optional_string(fields, "intent", path)?,
        callout,
    })
}

fn redact_properties(value: &Value) -> Result<RedactProperties, String> {
    let path = "redact";
    let fields = object_fields(value, path)?;
    check_keys(
        fields,
        &[
            "overlayText",
            "defaultAppearance",
            "quadding",
            "fillColor",
            "repeat",
        ],
        path,
    )?;
    let quadding = match field_value(fields, "quadding") {
        None | Some(Value::Null) => None,
        Some(Value::Number(number))
            if number.is_finite() && number.fract() == 0.0 && (0.0..=2.0).contains(number) =>
        {
            Some(*number as i64)
        }
        Some(_) => return Err(format!("{path}: `quadding` must be 0, 1, 2 or null")),
    };
    let fill_color = match field_value(fields, "fillColor") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(items)) if items.is_empty() => Vec::new(),
        Some(Value::Array(items)) if items.len() == 3 => {
            let mut out = Vec::with_capacity(3);
            for (index, item) in items.iter().enumerate() {
                match item {
                    Value::Number(number) if number.is_finite() && (0.0..=1.0).contains(number) => {
                        out.push(*number);
                    }
                    _ => {
                        return Err(format!("{path}: `fillColor`[{index}] must be in 0..=1"));
                    }
                }
            }
            out
        }
        Some(_) => {
            return Err(format!(
                "{path}: `fillColor` must be an array of three numbers or null"
            ));
        }
    };
    let repeat = match field_value(fields, "repeat") {
        None | Some(Value::Null) => None,
        Some(Value::Bool(flag)) => Some(*flag),
        Some(_) => return Err(format!("{path}: `repeat` must be true, false or null")),
    };
    Ok(RedactProperties {
        overlay_text: optional_string(fields, "overlayText", path)?,
        default_appearance: optional_string(fields, "defaultAppearance", path)?,
        quadding,
        fill_color,
        repeat,
    })
}

pub(crate) fn annotation_details(value: &Value) -> Result<AnnotationDetails, String> {
    let path = "annotationDetails";
    let fields = object_fields(value, path)?;
    check_keys(
        fields,
        &[
            "rectDifferences",
            "freeText",
            "redact",
            "measure",
            "geospatial",
        ],
        path,
    )?;
    let rect_differences = match field_value(fields, "rectDifferences") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(value) => Some(Some(number4(
            value,
            "annotationDetails: `rectDifferences`",
        )?)),
    };
    let free_text = match field_value(fields, "freeText") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(value) => Some(Some(free_text_properties(value)?)),
    };
    let redact = match field_value(fields, "redact") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(value) => Some(Some(redact_properties(value)?)),
    };
    let measure = match field_value(fields, "measure") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(value) => Some(Some(crate::authoring_json::measurement(value)?)),
    };
    let geospatial = match field_value(fields, "geospatial") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(value) => Some(Some(crate::authoring_json::geospatial(value)?)),
    };
    if measure.is_some() && geospatial.is_some() {
        return Err(format!(
            "{path}: `measure` and `geospatial` cannot both be set"
        ));
    }
    if rect_differences.is_none()
        && free_text.is_none()
        && redact.is_none()
        && measure.is_none()
        && geospatial.is_none()
    {
        return Err(format!(
            "{path}: at least one of `rectDifferences`, `freeText`, `redact`, `measure` or `geospatial` is required"
        ));
    }
    Ok(AnnotationDetails {
        rect_differences,
        free_text,
        redact,
        measure,
        geospatial,
    })
}
