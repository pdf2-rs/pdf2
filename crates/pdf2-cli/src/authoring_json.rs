//! JSON input shapes for the grouped PDF 2.0 metadata authoring commands.
//!
//! The shapes mirror what `measurements`, `geospatial` and `requirements`
//! print with `--json`, minus the read-only `page` wrapper. Unknown fields,
//! duplicate fields and wrong types are refused with a descriptive message.

use std::path::{Path, PathBuf};

use crate::json_parse::{self, Value};
use crate::outlines_edit::{destination_from_json, object_fields, page_number, string_field};
use pdf2::{
    CoordinateSystem, DestinationView, DeveloperExtension, DocumentRequirement, Geospatial,
    Measurement, NamedDestinationEntry, OutlineDestination, OutputIntentEntry, ViewerPreferences,
    ViewerPrintPreferences,
};

/// Ceiling on one authoring JSON array, matching the library's readers and
/// the wasm argument parsers.
const MAX_ARRAY_ENTRIES: usize = 4096;

fn check_array_len(items: &[Value], path: &str, name: &str) -> Result<(), String> {
    if items.len() > MAX_ARRAY_ENTRIES {
        return Err(format!(
            "{path}: too many entries in `{name}` ({} > {MAX_ARRAY_ENTRIES})",
            items.len()
        ));
    }
    Ok(())
}

/// Read and parse one JSON file.
pub(crate) fn read(path: &Path) -> Result<Value, String> {
    let bytes = json_parse::read_bounded(path)?;
    json_parse::parse(&bytes)
}

/// Convert a measurement JSON object to [`Measurement`].
pub(crate) fn measurement(value: &Value) -> Result<Measurement, String> {
    let path = "measurement";
    let fields = object_fields(value, path)?;
    let mut subtype = None;
    let mut scale_ratio = None;
    for (key, value) in fields {
        match key.as_str() {
            "subtype" => subtype = Some(string_field(value, path, "subtype")?.to_owned()),
            "scaleRatio" => scale_ratio = nullable_string(value, path, "scaleRatio")?,
            other => return Err(format!("{path}: unknown field `{other}`")),
        }
    }
    let subtype = subtype.ok_or_else(|| format!("{path}: missing `subtype`"))?;
    Ok(Measurement {
        subtype,
        scale_ratio,
    })
}

/// Convert a geospatial JSON object to [`Geospatial`].
pub(crate) fn geospatial(value: &Value) -> Result<Geospatial, String> {
    let path = "geospatial";
    let fields = object_fields(value, path)?;
    let mut bounds = Vec::new();
    let mut gcs = None;
    let mut dcs = None;
    let mut pdu = Vec::new();
    let mut gpts = Vec::new();
    let mut lpts = Vec::new();
    let mut pcsm = None;
    for (key, value) in fields {
        match key.as_str() {
            "bounds" => bounds = number_list(value, path, "bounds")?,
            "gcs" => {
                gcs = Some(coordinate_system(value, &format!("{path} > gcs"))?);
            }
            "dcs" => {
                dcs = match value {
                    Value::Null => None,
                    _ => Some(coordinate_system(value, &format!("{path} > dcs"))?),
                };
            }
            "pdu" => pdu = string_list(value, path, "pdu")?,
            "gpts" => gpts = number_list(value, path, "gpts")?,
            "lpts" => lpts = number_list(value, path, "lpts")?,
            "pcsm" => {
                pcsm = match value {
                    Value::Null => None,
                    _ => Some(number_list(value, path, "pcsm")?),
                };
            }
            other => return Err(format!("{path}: unknown field `{other}`")),
        }
    }
    let gcs = gcs.ok_or_else(|| format!("{path}: missing `gcs`"))?;
    Ok(Geospatial {
        bounds,
        gcs,
        dcs,
        pdu,
        gpts,
        lpts,
        pcsm,
    })
}

/// Convert a requirements JSON array to [`DocumentRequirement`] entries.
pub(crate) fn requirements(value: &Value) -> Result<Vec<DocumentRequirement>, String> {
    let Value::Array(items) = value else {
        return Err("the requirements list must be a JSON array".to_owned());
    };
    check_array_len(items, "requirements", "entries")?;
    items
        .iter()
        .enumerate()
        .map(|(index, item)| requirement(item, &format!("requirement {}", index + 1)))
        .collect()
}

fn requirement(value: &Value, path: &str) -> Result<DocumentRequirement, String> {
    let fields = object_fields(value, path)?;
    let mut requirement_type = None;
    let mut subtype = None;
    let mut version = None;
    let mut info = None;
    for (key, value) in fields {
        match key.as_str() {
            "requirementType" => {
                requirement_type = nullable_string(value, path, "requirementType")?
            }
            "subtype" => subtype = Some(string_field(value, path, "subtype")?.to_owned()),
            "version" => version = nullable_string(value, path, "version")?,
            "info" => info = nullable_string(value, path, "info")?,
            other => return Err(format!("{path}: unknown field `{other}`")),
        }
    }
    let subtype = subtype.ok_or_else(|| format!("{path}: missing `subtype`"))?;
    Ok(DocumentRequirement {
        requirement_type,
        subtype,
        version,
        info,
    })
}

fn coordinate_system(value: &Value, path: &str) -> Result<CoordinateSystem, String> {
    let fields = object_fields(value, path)?;
    let mut kind = None;
    let mut epsg = None;
    let mut wkt = None;
    for (key, value) in fields {
        match key.as_str() {
            "type" => kind = nullable_string(value, path, "type")?,
            "epsg" => epsg = integer_or_null(value, path, "epsg")?,
            "wkt" => wkt = nullable_string(value, path, "wkt")?,
            other => return Err(format!("{path}: unknown field `{other}`")),
        }
    }
    Ok(CoordinateSystem { kind, epsg, wkt })
}

/// Convert a named destinations JSON array to library entries. Each object
/// has a `name` and either a outline-shaped `destination` or a flat one-based
/// `page` shorthand for `/Fit`.
pub(crate) fn named_destinations(value: &Value) -> Result<Vec<NamedDestinationEntry>, String> {
    let Value::Array(items) = value else {
        return Err("named destinations must be a JSON array".to_owned());
    };
    check_array_len(items, "named destinations", "entries")?;
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let path = format!("destination {}", index + 1);
            let fields = object_fields(item, &path)?;
            let mut name: Option<String> = None;
            let mut destination: Option<OutlineDestination> = None;
            let mut has_destination = false;
            let mut has_page = false;
            for (key, value) in fields {
                match key.as_str() {
                    "name" => name = Some(string_field(value, &path, "name")?.to_owned()),
                    "destination" => {
                        if has_page {
                            return Err(format!("{path}: give `destination` or `page`, not both"));
                        }
                        has_destination = true;
                        destination = Some(destination_from_json(value, &path)?);
                    }
                    "page" => {
                        if has_destination {
                            return Err(format!("{path}: give `destination` or `page`, not both"));
                        }
                        has_page = true;
                        let page = page_number(value, &format!("{path} > page"))?;
                        destination = Some(OutlineDestination {
                            page: page - 1,
                            view: DestinationView::Fit,
                        });
                    }
                    other => return Err(format!("{path}: unknown field `{other}`")),
                }
            }
            let name = name.ok_or_else(|| format!("{path}: missing `name`"))?;
            let destination =
                destination.ok_or_else(|| format!("{path}: missing `destination` or `page`"))?;
            Ok(NamedDestinationEntry { name, destination })
        })
        .collect()
}

/// Convert a viewer preferences JSON object matching `viewer --json` to
/// [`ViewerPreferences`] and [`ViewerPrintPreferences`]; omitted flags are false
/// and omitted names are absent.
pub(crate) fn viewer_preferences(
    value: &Value,
) -> Result<
    (
        ViewerPreferences,
        ViewerPrintPreferences,
        pdf2::ViewerBoundaryPreferences,
    ),
    String,
> {
    let path = "viewerPreferences";
    let fields = object_fields(value, path)?;
    let mut preferences = ViewerPreferences::default();
    let mut print = ViewerPrintPreferences::default();
    let mut boundaries = pdf2::ViewerBoundaryPreferences::default();
    for (key, value) in fields {
        match key.as_str() {
            "hideToolbar" => preferences.hide_toolbar = bool_field(value, path, "hideToolbar")?,
            "hideMenubar" => preferences.hide_menubar = bool_field(value, path, "hideMenubar")?,
            "hideWindowUI" => preferences.hide_window_ui = bool_field(value, path, "hideWindowUI")?,
            "fitWindow" => preferences.fit_window = bool_field(value, path, "fitWindow")?,
            "centerWindow" => preferences.center_window = bool_field(value, path, "centerWindow")?,
            "displayDocTitle" => {
                preferences.display_doc_title = bool_field(value, path, "displayDocTitle")?
            }
            "directionRightToLeft" => {
                preferences.direction_right_to_left =
                    bool_field(value, path, "directionRightToLeft")?
            }
            "printScalingNone" => {
                preferences.print_scaling_none = bool_field(value, path, "printScalingNone")?
            }
            "pickTrayByPdfSize" => {
                preferences.pick_tray_by_pdf_size = bool_field(value, path, "pickTrayByPdfSize")?
            }
            "nonFullScreenPageMode" => {
                preferences.non_full_screen_page_mode =
                    nullable_string(value, path, "nonFullScreenPageMode")?
            }
            "duplex" => preferences.duplex = nullable_string(value, path, "duplex")?,
            "printPageRange" => print.print_page_range = page_ranges(value, path)?,
            "numCopies" => {
                let copies = integer_or_null(value, path, "numCopies")?;
                print.num_copies = match copies {
                    None => None,
                    Some(copies) => Some(
                        u32::try_from(copies)
                            .map_err(|_| format!("{path}: `numCopies` is out of range"))?,
                    ),
                };
            }
            "enforce" => print.enforce = string_list(value, path, "enforce")?,
            "viewArea" => boundaries.view_area = nullable_string(value, path, "viewArea")?,
            "viewClip" => boundaries.view_clip = nullable_string(value, path, "viewClip")?,
            "printArea" => boundaries.print_area = nullable_string(value, path, "printArea")?,
            "printClip" => boundaries.print_clip = nullable_string(value, path, "printClip")?,
            other => return Err(format!("{path}: unknown field `{other}`")),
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
            return Err(format!(
                "{path}: `{key}` must be MediaBox, CropBox, BleedBox, TrimBox or ArtBox"
            ));
        }
    }
    Ok((preferences, print, boundaries))
}

fn page_ranges(value: &Value, path: &str) -> Result<Vec<(u32, u32)>, String> {
    let Value::Array(items) = value else {
        return Err(format!(
            "{path}: `printPageRange` must be an array of [first, last] pairs"
        ));
    };
    check_array_len(items, path, "printPageRange")?;
    let mut ranges = Vec::with_capacity(items.len());
    for item in items {
        let Value::Array(pair) = item else {
            return Err(format!(
                "{path}: `printPageRange` must be an array of [first, last] pairs"
            ));
        };
        if pair.len() != 2 {
            return Err(format!(
                "{path}: each printPageRange pair needs two page numbers"
            ));
        }
        let number = |item: &Value| -> Result<u32, String> {
            match item {
                Value::Number(n)
                    if n.is_finite() && n.fract() == 0.0 && *n >= 0.0 && *n <= u32::MAX as f64 =>
                {
                    Ok(*n as u32)
                }
                _ => Err(format!(
                    "{path}: printPageRange page numbers must be non-negative integers"
                )),
            }
        };
        ranges.push((number(&pair[0])?, number(&pair[1])?));
    }
    Ok(ranges)
}

fn bool_field(value: &Value, path: &str, name: &str) -> Result<bool, String> {
    match value {
        Value::Bool(flag) => Ok(*flag),
        _ => Err(format!("{path}: `{name}` must be true or false")),
    }
}

fn nullable_string(value: &Value, path: &str, name: &str) -> Result<Option<String>, String> {
    match value {
        Value::Null => Ok(None),
        Value::String(_) => Ok(Some(string_field(value, path, name)?.to_owned())),
        _ => Err(format!("{path}: `{name}` must be a string or null")),
    }
}

fn integer_or_null(value: &Value, path: &str, name: &str) -> Result<Option<i64>, String> {
    match value {
        Value::Null => Ok(None),
        Value::Number(number)
            if number.is_finite()
                && number.fract() == 0.0
                && *number >= i64::MIN as f64
                && *number < i64::MAX as f64 =>
        {
            Ok(Some(*number as i64))
        }
        _ => Err(format!("{path}: `{name}` must be an integer or null")),
    }
}

fn number_list(value: &Value, path: &str, name: &str) -> Result<Vec<f64>, String> {
    let Value::Array(items) = value else {
        return Err(format!("{path}: `{name}` must be an array of numbers"));
    };
    check_array_len(items, path, name)?;
    items
        .iter()
        .map(|item| match item {
            Value::Number(number) => Ok(*number),
            _ => Err(format!("{path}: `{name}` must be an array of numbers")),
        })
        .collect()
}

fn string_list(value: &Value, path: &str, name: &str) -> Result<Vec<String>, String> {
    let Value::Array(items) = value else {
        return Err(format!("{path}: `{name}` must be an array of strings"));
    };
    check_array_len(items, path, name)?;
    items
        .iter()
        .map(|item| match item {
            Value::String(text) => Ok(text.clone()),
            _ => Err(format!("{path}: `{name}` must be an array of strings")),
        })
        .collect()
}

/// Convert an `/Extensions` JSON array to developer extension entries.
pub(crate) fn extensions(value: &Value) -> Result<Vec<DeveloperExtension>, String> {
    let Value::Array(items) = value else {
        return Err("extensions must be a JSON array".to_owned());
    };
    check_array_len(items, "extensions", "entries")?;
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let path = format!("extension {}", index + 1);
            let fields = object_fields(item, &path)?;
            let mut developer = None;
            let mut base_version = None;
            let mut extension_level = None;
            for (key, value) in fields {
                match key.as_str() {
                    "developer" => {
                        developer = Some(string_field(value, &path, "developer")?.to_owned())
                    }
                    "baseVersion" => base_version = nullable_string(value, &path, "baseVersion")?,
                    "extensionLevel" => {
                        extension_level = integer_or_null(value, &path, "extensionLevel")?
                    }
                    other => return Err(format!("{path}: unknown field `{other}`")),
                }
            }
            let developer = developer.ok_or_else(|| format!("{path}: missing `developer`"))?;
            Ok(DeveloperExtension {
                developer,
                base_version,
                extension_level,
            })
        })
        .collect()
}

/// One output intent parsed from JSON, with its profile file path if any.
pub(crate) struct OutputIntentJson {
    pub(crate) entry: OutputIntentEntry,
    pub(crate) profile_path: Option<PathBuf>,
}

/// Convert an `/OutputIntents` JSON array to authoring entries.
pub(crate) fn output_intents(value: &Value) -> Result<Vec<OutputIntentJson>, String> {
    let Value::Array(items) = value else {
        return Err("output intents must be a JSON array".to_owned());
    };
    check_array_len(items, "output intents", "entries")?;
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let path = format!("output intent {}", index + 1);
            let fields = object_fields(item, &path)?;
            let mut subtype = None;
            let mut identifier = None;
            let mut condition = None;
            let mut registry = None;
            let mut info = None;
            let mut profile_path = None;
            let mut components = None;
            for (key, value) in fields {
                match key.as_str() {
                    "subtype" => subtype = Some(string_field(value, &path, "subtype")?.to_owned()),
                    "outputConditionIdentifier" => {
                        identifier = nullable_string(value, &path, "outputConditionIdentifier")?
                    }
                    "outputCondition" => {
                        condition = nullable_string(value, &path, "outputCondition")?
                    }
                    "registryName" => registry = nullable_string(value, &path, "registryName")?,
                    "info" => info = nullable_string(value, &path, "info")?,
                    "profileFile" => {
                        profile_path =
                            Some(PathBuf::from(string_field(value, &path, "profileFile")?))
                    }
                    "profileComponents" => {
                        components = integer_or_null(value, &path, "profileComponents")?
                    }
                    other => return Err(format!("{path}: unknown field `{other}`")),
                }
            }
            let subtype = subtype.ok_or_else(|| format!("{path}: missing `subtype`"))?;
            Ok(OutputIntentJson {
                entry: OutputIntentEntry {
                    subtype,
                    output_condition_identifier: identifier,
                    output_condition: condition,
                    registry_name: registry,
                    info,
                    profile: None,
                    profile_components: components,
                },
                profile_path,
            })
        })
        .collect()
}
