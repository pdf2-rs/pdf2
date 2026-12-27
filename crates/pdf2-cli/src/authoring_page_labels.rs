//! JSON input shape for `set-page-labels --ranges`.
//!
//! The array mirrors the `ranges` entries `page-label-ranges --json` prints:
//! zero-based `start`, optional `style` and `prefix`, and optional positive
//! `first` (default 1). Unknown fields, duplicate fields and wrong types are
//! refused with a descriptive message.

use std::collections::BTreeSet;

use pdf2::PageLabelRange;

use crate::json_parse::Value;
use crate::outlines_edit::{object_fields, string_field};

/// Most ranges one call accepts, matching the library's `/PageLabels` cap.
const MAX_RANGES: usize = 4096;
/// Longest prefix in bytes, matching the library's `/P` prefix cap.
const MAX_PREFIX_BYTES: usize = 4096;

/// Convert a page-label ranges JSON array to library entries.
pub(crate) fn page_label_ranges(value: &Value) -> Result<Vec<PageLabelRange>, String> {
    let Value::Array(items) = value else {
        return Err("page label ranges must be a JSON array".to_owned());
    };
    if items.is_empty() {
        return Err("page label ranges must not be empty".to_owned());
    }
    if items.len() > MAX_RANGES {
        return Err(format!(
            "too many page label ranges ({} > {MAX_RANGES})",
            items.len()
        ));
    }
    let mut ranges = Vec::with_capacity(items.len());
    let mut starts = BTreeSet::new();
    for (index, item) in items.iter().enumerate() {
        let path = format!("page label range {}", index + 1);
        let fields = object_fields(item, &path)?;
        let mut start = None;
        let mut style = None;
        let mut prefix = None;
        let mut first = 1i64;
        for (key, value) in fields {
            match key.as_str() {
                "start" => start = Some(start_field(value, &path)?),
                "style" => style = nullable_string(value, &path, "style")?,
                "prefix" => prefix = nullable_string(value, &path, "prefix")?,
                "first" => first = first_field(value, &path)?,
                other => return Err(format!("{path}: unknown field `{other}`")),
            }
        }
        let start = start.ok_or_else(|| format!("{path}: missing `start`"))?;
        if !starts.insert(start) {
            return Err(format!("{path}: duplicate start {start}"));
        }
        if let Some(style) = &style
            && !matches!(style.as_str(), "D" | "R" | "r" | "A" | "a")
        {
            return Err(format!("{path}: unknown style `{style}`"));
        }
        if let Some(prefix) = &prefix
            && prefix.len() > MAX_PREFIX_BYTES
        {
            return Err(format!("{path}: `prefix` exceeds {MAX_PREFIX_BYTES} bytes"));
        }
        ranges.push(PageLabelRange {
            start,
            style,
            prefix,
            first,
        });
    }
    Ok(ranges)
}

fn start_field(value: &Value, path: &str) -> Result<usize, String> {
    let Value::Number(number) = value else {
        return Err(format!("{path}: `start` must be a non-negative integer"));
    };
    if !number.is_finite() || number.fract() != 0.0 || *number < 0.0 || *number > usize::MAX as f64
    {
        return Err(format!("{path}: `start` must be a non-negative integer"));
    }
    Ok(*number as usize)
}

fn first_field(value: &Value, path: &str) -> Result<i64, String> {
    if matches!(value, Value::Null) {
        return Ok(1);
    }
    let Value::Number(number) = value else {
        return Err(format!("{path}: `first` must be a positive integer"));
    };
    if !number.is_finite() || number.fract() != 0.0 || *number < 1.0 || *number >= i64::MAX as f64 {
        return Err(format!("{path}: `first` must be a positive integer"));
    }
    Ok(*number as i64)
}

fn nullable_string(value: &Value, path: &str, name: &str) -> Result<Option<String>, String> {
    match value {
        Value::Null => Ok(None),
        Value::String(_) => Ok(Some(string_field(value, path, name)?.to_owned())),
        _ => Err(format!("{path}: `{name}` must be a string or null")),
    }
}
