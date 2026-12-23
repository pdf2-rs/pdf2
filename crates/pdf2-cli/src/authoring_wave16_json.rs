//! JSON shape for the wave 16 `set-annotation-properties` command.

use pdf2::{AnnotationReviewState, LineEndings};

use crate::authoring_wave11_json::{check_keys, field_value, optional_string};
use crate::json_parse::Value;
use crate::outlines_edit::{object_fields, string_field};

/// Parsed annotation property updates; `None` leaves a property unchanged and
/// `Some(None)` clears it.
#[derive(Debug, Default)]
pub(crate) struct AnnotationProperties {
    pub(crate) review_state: Option<Option<AnnotationReviewState>>,
    pub(crate) highlight: Option<Option<String>>,
    pub(crate) line_endings: Option<Option<LineEndings>>,
    pub(crate) popup: Option<Option<usize>>,
    pub(crate) layer: Option<Option<String>>,
}

fn review_state(value: &Value, path: &str) -> Result<AnnotationReviewState, String> {
    let fields = object_fields(value, path)?;
    check_keys(fields, &["model", "state"], path)?;
    let model = field_value(fields, "model").ok_or_else(|| format!("{path}: missing `model`"))?;
    let state = field_value(fields, "state").ok_or_else(|| format!("{path}: missing `state`"))?;
    Ok(AnnotationReviewState {
        model: string_field(model, path, "model")?.to_owned(),
        state: string_field(state, path, "state")?.to_owned(),
    })
}

fn line_endings(value: &Value, path: &str) -> Result<LineEndings, String> {
    let items = match value {
        Value::Array(items) if items.len() == 2 => items,
        _ => {
            return Err(format!(
                "{path}: `lineEndings` must be an array of two style names"
            ));
        }
    };
    Ok(LineEndings {
        start: string_field(&items[0], path, "lineEndings[0]")?.to_owned(),
        end: string_field(&items[1], path, "lineEndings[1]")?.to_owned(),
    })
}

fn popup_index(value: &Value, path: &str) -> Result<usize, String> {
    match value {
        Value::Number(number)
            if number.is_finite()
                && number.fract() == 0.0
                && *number >= 1.0
                && *number <= usize::MAX as f64 =>
        {
            Ok(*number as usize - 1)
        }
        _ => Err(format!(
            "{path}: `popup` must be a positive annotation index"
        )),
    }
}

/// Convert an annotation properties JSON object.
pub(crate) fn properties(value: &Value) -> Result<AnnotationProperties, String> {
    let path = "annotationProperties";
    let fields = object_fields(value, path)?;
    check_keys(
        fields,
        &["reviewState", "highlight", "lineEndings", "popup", "layer"],
        path,
    )?;
    let mut out = AnnotationProperties::default();
    if let Some(value) = field_value(fields, "reviewState") {
        out.review_state = Some(match value {
            Value::Null => None,
            _ => Some(review_state(value, &format!("{path}.reviewState"))?),
        });
    }
    if field_value(fields, "highlight").is_some() {
        out.highlight = Some(optional_string(fields, "highlight", path)?);
    }
    if let Some(value) = field_value(fields, "lineEndings") {
        out.line_endings = Some(match value {
            Value::Null => None,
            _ => Some(line_endings(value, &format!("{path}.lineEndings"))?),
        });
    }
    if let Some(value) = field_value(fields, "popup") {
        out.popup = Some(match value {
            Value::Null => None,
            _ => Some(popup_index(value, &format!("{path}.popup"))?),
        });
    }
    if field_value(fields, "layer").is_some() {
        out.layer = Some(optional_string(fields, "layer", path)?);
    }
    Ok(out)
}
