//! Strict JavaScript argument parsers shared by document editing and the
//! new-document builder: viewer preferences and page label ranges.

use pdf2::{PageLabelRange, ViewerPreferences, ViewerPrintPreferences};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

const VIEWER_FLAGS: [&str; 9] = [
    "hideToolbar",
    "hideMenubar",
    "hideWindowUI",
    "fitWindow",
    "centerWindow",
    "displayDocTitle",
    "directionRightToLeft",
    "printScalingNone",
    "pickTrayByPdfSize",
];
const VIEWER_NAMES: [&str; 2] = ["nonFullScreenPageMode", "duplex"];
const LABEL_FIELDS: [&str; 4] = ["start", "style", "prefix", "first"];

fn field(value: &JsValue, key: &str) -> Result<JsValue, JsError> {
    js_sys::Reflect::get(value, &JsValue::from_str(key))
        .map_err(|_| JsError::new(&format!("reading `{key}`")))
}

fn check_object(value: &JsValue, path: &str, allowed: &[&str]) -> Result<(), JsError> {
    if !value.is_object() || value.is_array() {
        return Err(JsError::new(&format!("{path} must be an object")));
    }
    let object: js_sys::Object = value
        .clone()
        .dyn_into()
        .map_err(|_| JsError::new(&format!("{path} must be an object")))?;
    for key in js_sys::Object::keys(&object).iter() {
        let name = key.as_string().unwrap_or_default();
        if !allowed.contains(&name.as_str()) {
            return Err(JsError::new(&format!("{path}: unknown field `{name}`")));
        }
    }
    Ok(())
}

fn flag(value: &JsValue, key: &str, path: &str) -> Result<bool, JsError> {
    let field = field(value, key)?;
    if field.is_undefined() || field.is_null() {
        return Ok(false);
    }
    field
        .as_bool()
        .ok_or_else(|| JsError::new(&format!("{path}: `{key}` must be true, false or null")))
}

fn name(value: &JsValue, key: &str, path: &str) -> Result<Option<String>, JsError> {
    let field = field(value, key)?;
    if field.is_undefined() || field.is_null() {
        return Ok(None);
    }
    field
        .as_string()
        .map(Some)
        .ok_or_else(|| JsError::new(&format!("{path}: `{key}` must be a string or null")))
}

/// Parse a `ViewerPreferences` object matching the `viewerPreferences` getter.
pub(crate) fn viewer_preferences(
    value: &JsValue,
) -> Result<
    (
        ViewerPreferences,
        ViewerPrintPreferences,
        pdf2::ViewerBoundaryPreferences,
    ),
    JsError,
> {
    let path = "viewer preferences";
    check_object(
        value,
        path,
        &[
            "hideToolbar",
            "hideMenubar",
            "hideWindowUI",
            "fitWindow",
            "centerWindow",
            "displayDocTitle",
            "directionRightToLeft",
            "printScalingNone",
            "pickTrayByPdfSize",
            "nonFullScreenPageMode",
            "duplex",
            "printPageRange",
            "numCopies",
            "enforce",
            "viewArea",
            "viewClip",
            "printArea",
            "printClip",
        ],
    )?;
    let mut parsed = ViewerPreferences {
        non_full_screen_page_mode: name(value, "nonFullScreenPageMode", path)?,
        duplex: name(value, "duplex", path)?,
        ..ViewerPreferences::default()
    };
    let print = ViewerPrintPreferences {
        print_page_range: page_ranges(value, path)?,
        num_copies: optional_u32(value, "numCopies", path)?,
        enforce: string_array(value, "enforce", path)?,
    };
    let boundaries = pdf2::ViewerBoundaryPreferences {
        view_area: name(value, "viewArea", path)?,
        view_clip: name(value, "viewClip", path)?,
        print_area: name(value, "printArea", path)?,
        print_clip: name(value, "printClip", path)?,
    };
    for key in VIEWER_FLAGS {
        let flag = flag(value, key, path)?;
        match key {
            "hideToolbar" => parsed.hide_toolbar = flag,
            "hideMenubar" => parsed.hide_menubar = flag,
            "hideWindowUI" => parsed.hide_window_ui = flag,
            "fitWindow" => parsed.fit_window = flag,
            "centerWindow" => parsed.center_window = flag,
            "displayDocTitle" => parsed.display_doc_title = flag,
            "directionRightToLeft" => parsed.direction_right_to_left = flag,
            "printScalingNone" => parsed.print_scaling_none = flag,
            "pickTrayByPdfSize" => parsed.pick_tray_by_pdf_size = flag,
            _ => {}
        }
    }
    for (key, value) in [
        ("viewArea", boundaries.view_area.as_deref()),
        ("viewClip", boundaries.view_clip.as_deref()),
        ("printArea", boundaries.print_area.as_deref()),
        ("printClip", boundaries.print_clip.as_deref()),
    ] {
        if let Some(name) = value
            && !pdf2::PAGE_BOUNDARY_NAMES.contains(&name)
        {
            return Err(JsError::new(&format!(
                "{path}: `{key}` must be MediaBox, CropBox, BleedBox, TrimBox or ArtBox"
            )));
        }
    }
    debug_assert_eq!(VIEWER_FLAGS.len() + VIEWER_NAMES.len(), 11);
    Ok((parsed, print, boundaries))
}

fn page_ranges(value: &JsValue, path: &str) -> Result<Vec<(u32, u32)>, JsError> {
    let field = field(value, "printPageRange")?;
    if field.is_undefined() || field.is_null() {
        return Ok(Vec::new());
    }
    let array: js_sys::Array = field.dyn_into().map_err(|_| {
        JsError::new(&format!(
            "{path}: `printPageRange` must be an array of [first, last] pairs"
        ))
    })?;
    if array.length() as usize > 4096 {
        return Err(JsError::new("page range pairs exceed 4096"));
    }
    let mut out = Vec::with_capacity(array.length() as usize);
    for index in 0..array.length() {
        let pair: js_sys::Array = array.get(index).dyn_into().map_err(|_| {
            JsError::new(&format!(
                "{path}: `printPageRange` must be an array of [first, last] pairs"
            ))
        })?;
        if pair.length() != 2 {
            return Err(JsError::new(
                "each printPageRange pair needs exactly two page numbers",
            ));
        }
        let number = |item: JsValue| -> Result<u32, JsError> {
            item.as_f64()
                .filter(|n| n.is_finite() && n.fract() == 0.0 && *n >= 0.0 && *n <= u32::MAX as f64)
                .map(|n| n as u32)
                .ok_or_else(|| {
                    JsError::new("printPageRange page numbers must be non-negative integers")
                })
        };
        out.push((number(pair.get(0))?, number(pair.get(1))?));
    }
    Ok(out)
}

fn optional_u32(value: &JsValue, key: &str, path: &str) -> Result<Option<u32>, JsError> {
    let field = field(value, key)?;
    if field.is_undefined() || field.is_null() {
        return Ok(None);
    }
    let number = field
        .as_f64()
        .filter(|n| n.is_finite() && n.fract() == 0.0 && *n >= 0.0 && *n <= u32::MAX as f64)
        .ok_or_else(|| {
            JsError::new(&format!(
                "{path}: `{key}` must be a non-negative integer or null"
            ))
        })?;
    Ok(Some(number as u32))
}

fn string_array(value: &JsValue, key: &str, path: &str) -> Result<Vec<String>, JsError> {
    let field = field(value, key)?;
    if field.is_undefined() || field.is_null() {
        return Ok(Vec::new());
    }
    let array: js_sys::Array = field
        .dyn_into()
        .map_err(|_| JsError::new(&format!("{path}: `{key}` must be an array of strings")))?;
    if array.length() as usize > 4096 {
        return Err(JsError::new(&format!(
            "{path}: `{key}` exceeds 4096 entries"
        )));
    }
    let mut out = Vec::with_capacity(array.length() as usize);
    for index in 0..array.length() {
        let text = array
            .get(index)
            .as_string()
            .ok_or_else(|| JsError::new(&format!("{path}: `{key}` must contain strings")))?;
        out.push(text);
    }
    Ok(out)
}

/// Parse a `/MarkInfo` object: `{marked?, suspects?, userProperties?}`.
pub(crate) fn mark_info(value: &JsValue) -> Result<pdf2::MarkInfo, JsError> {
    let path = "mark info";
    check_object(value, path, &["marked", "suspects", "userProperties"])?;
    Ok(pdf2::MarkInfo {
        marked: flag(value, "marked", path)?,
        suspects: flag(value, "suspects", path)?,
        user_properties: flag(value, "userProperties", path)?,
    })
}

/// Parse one page label range object matching the editing `setPageLabels` API.
pub(crate) fn page_label_range(value: &JsValue) -> Result<PageLabelRange, JsError> {
    let path = "page label range";
    check_object(value, path, &LABEL_FIELDS)?;
    let start_field = field(value, "start")?;
    let start = start_field
        .as_f64()
        .filter(|number| number.is_finite() && *number >= 0.0 && number.fract() == 0.0)
        .ok_or_else(|| JsError::new("a page label range needs a non-negative integer start"))?;
    if start > usize::MAX as f64 {
        return Err(JsError::new("a page label range start is too large"));
    }
    let style = optional_string(value, "style", path)?;
    let prefix = optional_string(value, "prefix", path)?;
    let first_field = field(value, "first")?;
    let first = if first_field.is_undefined() || first_field.is_null() {
        1
    } else {
        let number = first_field
            .as_f64()
            .filter(|number| {
                number.is_finite()
                    && *number >= 1.0
                    && number.fract() == 0.0
                    && *number < i64::MAX as f64
            })
            .ok_or_else(|| JsError::new("a page label `first` must be a positive integer"))?;
        number as i64
    };
    Ok(PageLabelRange {
        start: start as usize,
        style,
        prefix,
        first,
    })
}

fn optional_string(value: &JsValue, key: &str, path: &str) -> Result<Option<String>, JsError> {
    let field = field(value, key)?;
    if field.is_undefined() || field.is_null() {
        return Ok(None);
    }
    field
        .as_string()
        .map(Some)
        .ok_or_else(|| JsError::new(&format!("{path}: `{key}` must be a string or null")))
}
