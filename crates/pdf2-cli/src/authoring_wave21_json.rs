//! JSON shapes for the wave 21 authoring commands.

use pdf2::{AttachmentParameters, PdfDate, Rect, SignatureFieldSpec};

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

/// Convert a signature field spec JSON object.
pub(crate) fn signature_field(value: &Value) -> Result<(Rect, SignatureFieldSpec), String> {
    let path = "signatureField";
    let fields = object_fields(value, path)?;
    check_keys(
        fields,
        &["name", "rect", "tooltip", "readOnly", "required"],
        path,
    )?;
    let rect = rect_field(fields, path)?;
    Ok((
        rect,
        SignatureFieldSpec {
            name: required_string(fields, "name", path)?,
            tooltip: optional_string(fields, "tooltip", path)?,
            read_only: bool_value(fields, "readOnly", false, path)?,
            required: bool_value(fields, "required", false, path)?,
        },
    ))
}

fn date_value(
    fields: &[(String, Value)],
    key: &str,
    path: &str,
) -> Result<Option<PdfDate>, String> {
    match optional_string(fields, key, path)? {
        None => Ok(None),
        Some(text) => PdfDate::parse(&text)
            .map(Some)
            .map_err(|_| format!("{path}: `{key}` is not a valid PDF date")),
    }
}

fn checksum_value(fields: &[(String, Value)], path: &str) -> Result<Option<Vec<u8>>, String> {
    match field_value(fields, "checksum") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.as_bytes().to_vec())),
        Some(Value::Array(items)) => {
            if items.len() > 64 {
                return Err(format!("{path}: `checksum` is longer than 64 bytes"));
            }
            let mut out = Vec::with_capacity(items.len());
            for (index, item) in items.iter().enumerate() {
                match item {
                    Value::Number(number)
                        if number.is_finite()
                            && number.fract() == 0.0
                            && (0.0..=255.0).contains(number) =>
                    {
                        out.push(*number as u8);
                    }
                    _ => {
                        return Err(format!(
                            "{path}: `checksum[{index}]` must be a byte (0..=255)"
                        ));
                    }
                }
            }
            Ok(Some(out))
        }
        Some(_) => Err(format!(
            "{path}: `checksum` must be a string or an array of bytes"
        )),
    }
}

/// Convert an embedded file parameters JSON object.
pub(crate) fn attachment_parameters(value: &Value) -> Result<AttachmentParameters, String> {
    let path = "attachmentParameters";
    let fields = object_fields(value, path)?;
    check_keys(
        fields,
        &[
            "subtype",
            "size",
            "creationDate",
            "modificationDate",
            "checksum",
        ],
        path,
    )?;
    let size = match field_value(fields, "size") {
        None | Some(Value::Null) => None,
        Some(Value::Number(number))
            if number.is_finite() && number.fract() == 0.0 && *number >= 0.0 =>
        {
            Some(*number as i64)
        }
        Some(_) => {
            return Err(format!(
                "{path}: `size` must be a non-negative integer or null"
            ));
        }
    };
    Ok(AttachmentParameters {
        subtype: optional_string(fields, "subtype", path)?,
        size,
        creation_date: date_value(fields, "creationDate", path)?,
        modification_date: date_value(fields, "modificationDate", path)?,
        checksum: checksum_value(fields, path)?,
    })
}
