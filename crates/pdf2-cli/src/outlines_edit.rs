//! `set-outlines`: replace the bookmark tree from JSON and save incrementally.

use std::collections::BTreeSet;
use std::path::Path;

use pdf2::{DestinationView, OutlineDestination, StyledActionOutlineEntry};

use crate::args::{Failure, Run};
use crate::commands::{at, display, open, path_text};
use crate::json;
use crate::json_parse::{self, Value};

/// Read the outline JSON file, replace the document's `/Outlines` tree and
/// write the incremental update to `out`. The input file is read and parsed
/// before anything is written, so `out` may name the input file.
pub fn set_outlines(run: &Run, outlines: &Path, out: &Path) -> Result<(), Failure> {
    let bytes = json_parse::read_bounded(outlines)
        .map_err(|error| Failure::input(format!("{}: {error}", path_text(outlines))))?;
    let value = json_parse::parse(&bytes)
        .map_err(|error| Failure::input(format!("{}: {error}", path_text(outlines))))?;
    let entries = entries_from_json(&value)
        .map_err(|error| Failure::input(format!("{}: {error}", path_text(outlines))))?;
    let mut edit = pdf2::MutableDocument::new(open(run)?);
    edit.set_outlines_styled(&entries)
        .map_err(|error| at(run, error))?;
    let saved = edit.save_incremental().map_err(|error| at(run, error))?;
    std::fs::write(out, saved).map_err(|error| {
        Failure::input(format!("{}: {}: {error}", display(run), path_text(out)))
    })?;
    let bookmarks = count_entries(&entries);
    if run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"bookmarks\":{bookmarks}}}",
            json::string(&display(run)),
            json::string(&path_text(out)),
        );
    } else if bookmarks == 0 {
        println!("wrote {}: outlines cleared", path_text(out));
    } else {
        println!("wrote {}: {bookmarks} bookmark(s)", path_text(out));
    }
    Ok(())
}

fn count_entries(entries: &[StyledActionOutlineEntry]) -> usize {
    entries
        .iter()
        .map(|entry| 1 + count_entries(&entry.children))
        .sum()
}

/// Convert the documented outline JSON array into library entries.
fn entries_from_json(value: &Value) -> Result<Vec<StyledActionOutlineEntry>, String> {
    let Value::Array(items) = value else {
        return Err("the outline tree must be a JSON array".to_owned());
    };
    items
        .iter()
        .enumerate()
        .map(|(index, item)| entry_from_json(item, &format!("bookmark {}", index + 1)))
        .collect()
}

fn entry_from_json(value: &Value, path: &str) -> Result<StyledActionOutlineEntry, String> {
    let fields = object_fields(value, path)?;
    let mut title: Option<String> = None;
    let mut destination: Option<OutlineDestination> = None;
    let mut action = None;
    let mut has_destination = false;
    let mut has_page = false;
    let mut open = false;
    let mut bold = false;
    let mut italic = false;
    let mut colour = None;
    let mut children = Vec::new();
    for (key, value) in fields {
        match key.as_str() {
            "title" => title = Some(string_field(value, path, "title")?.to_owned()),
            "destination" => {
                if has_page {
                    return Err(format!("{path}: give `destination` or `page`, not both"));
                }
                has_destination = true;
                destination = match value {
                    Value::Null => None,
                    _ => Some(destination_from_json(value, path)?),
                };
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
            "action" => {
                action = match value {
                    Value::Null => None,
                    _ => Some(crate::action_detail_json::action_detail_from_json(
                        value,
                        &format!("{path} > action"),
                    )?),
                };
            }
            "open" => open = bool_field(value, path, "open")?,
            "bold" => bold = bool_field(value, path, "bold")?,
            "italic" => italic = bool_field(value, path, "italic")?,
            "colour" => colour = colour_field(value, &format!("{path} > colour"))?,
            "children" => {
                let Value::Array(items) = value else {
                    return Err(format!("{path}: `children` must be an array"));
                };
                children = items
                    .iter()
                    .enumerate()
                    .map(|(index, item)| {
                        entry_from_json(item, &format!("{path} > children[{}]", index + 1))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
            }
            other => return Err(format!("{path}: unknown field `{other}`")),
        }
    }
    let title = title.ok_or_else(|| format!("{path}: missing `title`"))?;
    Ok(StyledActionOutlineEntry {
        title,
        destination,
        action,
        open,
        bold,
        italic,
        colour,
        children,
    })
}

pub(crate) fn destination_from_json(
    value: &Value,
    path: &str,
) -> Result<OutlineDestination, String> {
    let path = format!("{path} > destination");
    let fields = object_fields(value, &path)?;
    let mut page: Option<usize> = None;
    let mut view = "fit".to_owned();
    let mut top: Option<Option<f64>> = None;
    let mut left: Option<Option<f64>> = None;
    let mut zoom: Option<Option<f64>> = None;
    let mut rect: Option<[f64; 4]> = None;
    for (key, value) in fields {
        match key.as_str() {
            "page" => page = Some(page_number(value, &path)?),
            "view" => view = string_field(value, &path, "view")?.to_owned(),
            "top" => top = Some(number_or_null(value, &path, "top")?),
            "left" => left = Some(number_or_null(value, &path, "left")?),
            "zoom" => zoom = Some(number_or_null(value, &path, "zoom")?),
            "rect" => rect = Some(rect_field(value, &path)?),
            other => return Err(format!("{path}: unknown field `{other}`")),
        }
    }
    let page = page.ok_or_else(|| format!("{path}: missing `page`"))?;
    let view = match view.as_str() {
        "fit" => {
            if top.is_some() || left.is_some() || zoom.is_some() || rect.is_some() {
                return Err(format!("{path}: view `fit` takes no extra fields"));
            }
            DestinationView::Fit
        }
        "fit-h" => {
            if left.is_some() || zoom.is_some() || rect.is_some() {
                return Err(format!("{path}: view `fit-h` only takes `top`"));
            }
            DestinationView::FitHorizontally(top.flatten())
        }
        "fit-v" => {
            if top.is_some() || zoom.is_some() || rect.is_some() {
                return Err(format!("{path}: view `fit-v` only takes `left`"));
            }
            DestinationView::FitVertically(left.flatten())
        }
        "fit-r" => {
            if top.is_some() || left.is_some() || zoom.is_some() {
                return Err(format!("{path}: view `fit-r` only takes `rect`"));
            }
            let rect = rect.ok_or_else(|| format!("{path}: view `fit-r` needs `rect`"))?;
            DestinationView::FitRectangle(rect)
        }
        "xyz" => {
            if rect.is_some() {
                return Err(format!("{path}: view `xyz` takes `left`, `top` and `zoom`"));
            }
            DestinationView::Xyz {
                left: left.flatten(),
                top: top.flatten(),
                zoom: zoom.flatten(),
            }
        }
        other => {
            return Err(format!(
                "{path}: unknown view `{other}` (expected fit, fit-h, fit-v, fit-r or xyz)"
            ));
        }
    };
    Ok(OutlineDestination {
        page: page - 1,
        view,
    })
}

pub(crate) fn object_fields<'a>(
    value: &'a Value,
    path: &str,
) -> Result<&'a [(String, Value)], String> {
    let Value::Object(fields) = value else {
        return Err(format!("{path}: expected a JSON object"));
    };
    let mut seen = BTreeSet::new();
    for (key, _) in fields {
        if !seen.insert(key.as_str()) {
            return Err(format!("{path}: duplicate field `{key}`"));
        }
    }
    Ok(fields.as_slice())
}

pub(crate) fn string_field<'a>(
    value: &'a Value,
    path: &str,
    name: &str,
) -> Result<&'a str, String> {
    match value {
        Value::String(text) => Ok(text),
        _ => Err(format!("{path}: `{name}` must be a string")),
    }
}

fn bool_field(value: &Value, path: &str, name: &str) -> Result<bool, String> {
    match value {
        Value::Bool(flag) => Ok(*flag),
        _ => Err(format!("{path}: `{name}` must be true or false")),
    }
}

fn number_or_null(value: &Value, path: &str, name: &str) -> Result<Option<f64>, String> {
    match value {
        Value::Null => Ok(None),
        Value::Number(number) => Ok(Some(*number)),
        _ => Err(format!("{path}: `{name}` must be a number or null")),
    }
}

pub(crate) fn page_number(value: &Value, path: &str) -> Result<usize, String> {
    let Value::Number(number) = value else {
        return Err(format!("{path}: `page` must be a positive integer"));
    };
    if *number < 1.0 || number.fract() != 0.0 || *number > usize::MAX as f64 {
        return Err(format!("{path}: `page` must be a positive integer"));
    }
    Ok(*number as usize)
}

fn colour_field(value: &Value, path: &str) -> Result<Option<[f64; 3]>, String> {
    match value {
        Value::Null => Ok(None),
        Value::Array(items) => {
            if items.len() != 3 {
                return Err(format!(
                    "{path}: `colour` must be an array of three numbers"
                ));
            }
            let mut out = [0.0; 3];
            for (index, slot) in out.iter_mut().enumerate() {
                *slot = match &items[index] {
                    Value::Number(number) if number.is_finite() && (0.0..=1.0).contains(number) => {
                        *number
                    }
                    _ => {
                        return Err(format!(
                            "{path}: `colour[{index}]` must be a finite number in 0..=1"
                        ));
                    }
                };
            }
            Ok(Some(out))
        }
        _ => Err(format!(
            "{path}: `colour` must be an array of three numbers or null"
        )),
    }
}

fn rect_field(value: &Value, path: &str) -> Result<[f64; 4], String> {
    let Value::Array(items) = value else {
        return Err(format!("{path}: `rect` must be an array of four numbers"));
    };
    let numbers: Result<Vec<f64>, String> = items
        .iter()
        .map(|item| match item {
            Value::Number(number) => Ok(*number),
            _ => Err(format!("{path}: `rect` must be an array of four numbers")),
        })
        .collect();
    let numbers = numbers?;
    if numbers.len() != 4 {
        return Err(format!("{path}: `rect` must be an array of four numbers"));
    }
    Ok([numbers[0], numbers[1], numbers[2], numbers[3]])
}
