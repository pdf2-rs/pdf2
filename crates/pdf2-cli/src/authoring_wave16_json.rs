//! JSON shape for the wave 16 `set-annotation-properties` command.

use pdf2::{
    ActionDetail, AnnotationAdditionalActions, AnnotationAppearanceCharacteristics,
    AnnotationBorderEffect, AnnotationReviewState, LineAnnotationProperties, LineEndings, PdfDate,
    TEXT_ANNOTATION_ICONS, TextAnnotationState,
};

use crate::action_detail_json::action_detail_from_json;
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
    pub(crate) rotation: Option<Option<i64>>,
    pub(crate) appearance: Option<Option<AnnotationAppearanceCharacteristics>>,
    pub(crate) quad_points: Option<Option<Vec<(f64, f64)>>>,
    pub(crate) color: Option<[f64; 3]>,
    pub(crate) interior_color: Option<Option<[f64; 3]>>,
    pub(crate) text_state: Option<Option<TextAnnotationState>>,
    pub(crate) creation_date: Option<Option<String>>,
    pub(crate) rich_text: Option<Option<String>>,
    pub(crate) line: Option<LineAnnotationProperties>,
    pub(crate) appearance_state: Option<Option<String>>,
    pub(crate) additional_actions: Option<Option<AnnotationAdditionalActions>>,
    pub(crate) border_effect: Option<Option<AnnotationBorderEffect>>,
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
fn rotation_value(value: &Value, path: &str) -> Result<i64, String> {
    match value {
        Value::Number(number)
            if number.is_finite()
                && number.fract() == 0.0
                && *number >= i64::MIN as f64
                && *number <= i64::MAX as f64 =>
        {
            Ok(*number as i64)
        }
        _ => Err(format!("{path}: `rotation` must be an integer")),
    }
}

fn color_value(value: &Value, path: &str) -> Result<Vec<f64>, String> {
    let Value::Array(items) = value else {
        return Err(format!("{path}: colour must be an array of numbers"));
    };
    let mut out = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        match item {
            Value::Number(number) if number.is_finite() && (0.0..=1.0).contains(number) => {
                out.push(*number);
            }
            _ => {
                return Err(format!(
                    "{path}[{index}]: colour components must be in 0..=1"
                ));
            }
        }
    }
    Ok(out)
}

fn annotation_colour(value: &Value, path: &str) -> Result<[f64; 3], String> {
    let Value::Array(items) = value else {
        return Err(format!("{path}: colour must be an array of three numbers"));
    };
    if items.len() != 3 {
        return Err(format!("{path}: colour needs exactly three components"));
    }
    let mut out = [0.0; 3];
    for (index, slot) in out.iter_mut().enumerate() {
        match &items[index] {
            Value::Number(number) if number.is_finite() && (0.0..=1.0).contains(number) => {
                *slot = *number;
            }
            _ => {
                return Err(format!(
                    "{path}[{index}]: colour components must be in 0..=1"
                ));
            }
        }
    }
    Ok(out)
}

fn appearance(value: &Value, path: &str) -> Result<AnnotationAppearanceCharacteristics, String> {
    let fields = object_fields(value, path)?;
    check_keys(
        fields,
        &["rotation", "borderColor", "backgroundColor", "caption"],
        path,
    )?;
    let rotation = match field_value(fields, "rotation") {
        None | Some(Value::Null) => None,
        Some(value) => Some(rotation_value(value, &format!("{path}.rotation"))?),
    };
    let border_color = match field_value(fields, "borderColor") {
        None | Some(Value::Null) => None,
        Some(value) => Some(color_value(value, &format!("{path}.borderColor"))?),
    };
    let background_color = match field_value(fields, "backgroundColor") {
        None | Some(Value::Null) => None,
        Some(value) => Some(color_value(value, &format!("{path}.backgroundColor"))?),
    };
    let caption = optional_string(fields, "caption", path)?;
    Ok(AnnotationAppearanceCharacteristics {
        rotation,
        border_color,
        background_color,
        caption,
    })
}

fn text_state(value: &Value, path: &str) -> Result<TextAnnotationState, String> {
    let fields = object_fields(value, path)?;
    check_keys(fields, &["icon", "open"], path)?;
    let icon = match field_value(fields, "icon") {
        None | Some(Value::Null) => String::from("Note"),
        Some(item) => string_field(item, path, "icon")?.to_owned(),
    };
    if !TEXT_ANNOTATION_ICONS.contains(&icon.as_str()) {
        return Err(format!(
            "{path}: `icon` must be one of {}",
            TEXT_ANNOTATION_ICONS.join(", ")
        ));
    }
    let open = match field_value(fields, "open") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(flag)) => *flag,
        Some(_) => return Err(format!("{path}: `open` must be true or false")),
    };
    Ok(TextAnnotationState { icon, open })
}

fn line_number(fields: &[(String, Value)], key: &str, path: &str) -> Result<Option<f64>, String> {
    match field_value(fields, key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(number)) if number.is_finite() => Ok(Some(*number)),
        Some(_) => Err(format!("{path}: `{key}` must be a finite number or null")),
    }
}

fn line_point(fields: &[(String, Value)], key: &str, path: &str) -> Result<(f64, f64), String> {
    let item = field_value(fields, key).ok_or_else(|| format!("{path}: missing `{key}`"))?;
    let Value::Array(items) = item else {
        return Err(format!(
            "{path}: `{key}` must be an array of two finite numbers"
        ));
    };
    if items.len() != 2 {
        return Err(format!(
            "{path}: `{key}` must be an array of two finite numbers"
        ));
    }
    let mut coordinates = [0.0; 2];
    for (slot, item) in coordinates.iter_mut().zip(items) {
        *slot = match item {
            Value::Number(number) if number.is_finite() => *number,
            _ => {
                return Err(format!(
                    "{path}: `{key}` must be an array of two finite numbers"
                ));
            }
        };
    }
    Ok((coordinates[0], coordinates[1]))
}

fn line_properties(value: &Value, path: &str) -> Result<LineAnnotationProperties, String> {
    let fields = object_fields(value, path)?;
    check_keys(
        fields,
        &[
            "start",
            "end",
            "leaderLength",
            "leaderExtension",
            "leaderOffset",
            "caption",
            "captionPosition",
            "captionOffset",
        ],
        path,
    )?;
    let caption = match field_value(fields, "caption") {
        None | Some(Value::Null) => None,
        Some(Value::Bool(flag)) => Some(*flag),
        Some(_) => return Err(format!("{path}: `caption` must be true, false or null")),
    };
    let caption_offset = match field_value(fields, "captionOffset") {
        None | Some(Value::Null) => None,
        Some(Value::Array(items)) if items.len() == 2 => {
            let mut offset = [0.0; 2];
            for (slot, item) in offset.iter_mut().zip(items) {
                *slot = match item {
                    Value::Number(number) if number.is_finite() => *number,
                    _ => {
                        return Err(format!(
                            "{path}: `captionOffset` must be an array of two finite numbers or null"
                        ));
                    }
                };
            }
            Some(offset)
        }
        Some(_) => {
            return Err(format!(
                "{path}: `captionOffset` must be an array of two finite numbers or null"
            ));
        }
    };
    Ok(LineAnnotationProperties {
        start: line_point(fields, "start", path)?,
        end: line_point(fields, "end", path)?,
        leader_length: line_number(fields, "leaderLength", path)?,
        leader_extension: line_number(fields, "leaderExtension", path)?,
        leader_offset: line_number(fields, "leaderOffset", path)?,
        caption,
        caption_position: optional_string(fields, "captionPosition", path)?,
        caption_offset,
    })
}

fn quad_points(value: &Value, path: &str) -> Result<Vec<(f64, f64)>, String> {
    let Value::Array(items) = value else {
        return Err(format!(
            "{path}: `quadPoints` must be an array of [x, y] pairs"
        ));
    };
    if items.len() > 4096 {
        return Err(format!("{path}: too many quad points"));
    }
    let mut out = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let Value::Array(pair) = item else {
            return Err(format!("{path}[{index}]: expected an [x, y] pair"));
        };
        if pair.len() != 2 {
            return Err(format!("{path}[{index}]: expected an [x, y] pair"));
        }
        let number = |value: &Value| -> Result<f64, String> {
            match value {
                Value::Number(number) if number.is_finite() => Ok(*number),
                _ => Err(format!(
                    "{path}[{index}]: coordinates must be finite numbers"
                )),
            }
        };
        out.push((number(&pair[0])?, number(&pair[1])?));
    }
    Ok(out)
}

fn annotation_trigger(
    fields: &[(String, Value)],
    key: &str,
    path: &str,
) -> Result<Option<ActionDetail>, String> {
    match field_value(fields, key) {
        None | Some(Value::Null) => Ok(None),
        Some(item) => action_detail_from_json(item, &format!("{path}.{key}")).map(Some),
    }
}

fn border_effect(value: &Value, path: &str) -> Result<AnnotationBorderEffect, String> {
    let fields = object_fields(value, path)?;
    check_keys(fields, &["style", "intensity"], path)?;
    let style = match field_value(fields, "style") {
        None | Some(Value::Null) => String::from("S"),
        Some(item) => string_field(item, path, "style")?.to_owned(),
    };
    let intensity = match field_value(fields, "intensity") {
        None | Some(Value::Null) => 0.0,
        Some(Value::Number(number)) if number.is_finite() => *number,
        Some(_) => return Err(format!("{path}: `intensity` must be a finite number")),
    };
    Ok(AnnotationBorderEffect { style, intensity })
}

fn annotation_actions(value: &Value, path: &str) -> Result<AnnotationAdditionalActions, String> {
    let fields = object_fields(value, path)?;
    check_keys(
        fields,
        &["enter", "exit", "mouseDown", "mouseUp", "focus", "blur"],
        path,
    )?;
    Ok(AnnotationAdditionalActions {
        enter: annotation_trigger(fields, "enter", path)?,
        exit: annotation_trigger(fields, "exit", path)?,
        mouse_down: annotation_trigger(fields, "mouseDown", path)?,
        mouse_up: annotation_trigger(fields, "mouseUp", path)?,
        focus: annotation_trigger(fields, "focus", path)?,
        blur: annotation_trigger(fields, "blur", path)?,
    })
}

pub(crate) fn properties(value: &Value) -> Result<AnnotationProperties, String> {
    let path = "annotationProperties";
    let fields = object_fields(value, path)?;
    check_keys(
        fields,
        &[
            "reviewState",
            "highlight",
            "lineEndings",
            "popup",
            "layer",
            "rotation",
            "appearance",
            "quadPoints",
            "color",
            "interiorColor",
            "textState",
            "creationDate",
            "richText",
            "line",
            "appearanceState",
            "additionalActions",
            "borderEffect",
        ],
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
    if let Some(value) = field_value(fields, "rotation") {
        out.rotation = Some(match value {
            Value::Null => None,
            value => Some(rotation_value(value, &format!("{path}.rotation"))?),
        });
    }
    if let Some(value) = field_value(fields, "appearance") {
        out.appearance = Some(match value {
            Value::Null => None,
            value => Some(appearance(value, &format!("{path}.appearance"))?),
        });
    }
    if let Some(value) = field_value(fields, "quadPoints") {
        out.quad_points = Some(match value {
            Value::Null => None,
            value => Some(quad_points(value, &format!("{path}.quadPoints"))?),
        });
    }
    if let Some(value) = field_value(fields, "color") {
        out.color = Some(annotation_colour(value, &format!("{path}.color"))?);
    }
    if let Some(value) = field_value(fields, "interiorColor") {
        out.interior_color = Some(match value {
            Value::Null => None,
            value => Some(annotation_colour(value, &format!("{path}.interiorColor"))?),
        });
    }
    if let Some(value) = field_value(fields, "textState") {
        out.text_state = Some(match value {
            Value::Null => None,
            value => Some(text_state(value, &format!("{path}.textState"))?),
        });
    }
    if field_value(fields, "creationDate").is_some() {
        out.creation_date = match optional_string(fields, "creationDate", path)? {
            None => Some(None),
            Some(text) => {
                PdfDate::parse(&text)
                    .map_err(|_| format!("{path}: `creationDate` is not a valid PDF date"))?;
                Some(Some(text))
            }
        };
    }
    if let Some(value) = field_value(fields, "line") {
        out.line = Some(line_properties(value, &format!("{path}.line"))?);
    }
    if field_value(fields, "appearanceState").is_some() {
        out.appearance_state = Some(optional_string(fields, "appearanceState", path)?);
    }
    if field_value(fields, "richText").is_some() {
        out.rich_text = Some(optional_string(fields, "richText", path)?);
    }
    if let Some(value) = field_value(fields, "additionalActions") {
        out.additional_actions = Some(match value {
            Value::Null => None,
            _ => Some(annotation_actions(
                value,
                &format!("{path}.additionalActions"),
            )?),
        });
    }
    if let Some(value) = field_value(fields, "borderEffect") {
        out.border_effect = Some(match value {
            Value::Null => None,
            value => Some(border_effect(value, &format!("{path}.borderEffect"))?),
        });
    }
    Ok(out)
}
