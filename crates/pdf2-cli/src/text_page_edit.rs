//! `add-text-page`: append a Unicode text page to an opened document.

use pdf2::{Document, MutableDocument, Rect, TextLine};

use crate::args_text_page::AddTextPage;
use crate::authoring_edit::load_json;
use crate::commands::{at, display, open, path_text};
use crate::json_parse::Value;
use crate::outlines_edit::object_fields;

const DEFAULT_WIDTH: f64 = 612.0;
const DEFAULT_HEIGHT: f64 = 792.0;
const MARGIN_X: f64 = 56.0;
const MARGIN_TOP: f64 = 72.0;
const LINE_SPACING: f64 = 1.5;
const MAX_LINES: usize = 10_000;

fn number_field(value: &Value, path: &str, name: &str) -> Result<f64, String> {
    match value {
        Value::Number(number) if number.is_finite() => Ok(*number),
        _ => Err(format!("{path}: `{name}` must be a finite number")),
    }
}

fn text_lines(value: &Value) -> Result<Vec<TextLine>, String> {
    let Value::Array(items) = value else {
        return Err("lines: expected a JSON array".to_owned());
    };
    if items.len() > MAX_LINES {
        return Err(format!(
            "lines: too many entries ({} > {MAX_LINES})",
            items.len()
        ));
    }
    let mut lines = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let path = format!("lines[{index}]");
        let fields = object_fields(item, &path)?;
        let mut text = None;
        let mut x = None;
        let mut y = None;
        let mut size = None;
        for (key, field) in fields {
            match key.as_str() {
                "text" => match field {
                    Value::String(value) => text = Some(value.clone()),
                    _ => return Err(format!("{path}: `text` must be a string")),
                },
                "x" => x = Some(number_field(field, &path, "x")?),
                "y" => y = Some(number_field(field, &path, "y")?),
                "size" => size = Some(number_field(field, &path, "size")?),
                other => return Err(format!("{path}: unknown field `{other}`")),
            }
        }
        let size = size.ok_or_else(|| format!("{path}: missing `size`"))?;
        if size <= 0.0 {
            return Err(format!("{path}: `size` must be positive"));
        }
        lines.push(TextLine {
            text: text.ok_or_else(|| format!("{path}: missing `text`"))?,
            x: x.ok_or_else(|| format!("{path}: missing `x`"))?,
            y: y.ok_or_else(|| format!("{path}: missing `y`"))?,
            font_size: size,
        });
    }
    Ok(lines)
}

pub(crate) fn page_size(
    document: &Document,
    width: Option<f64>,
    height: Option<f64>,
) -> (f64, f64) {
    let inherited = document
        .page(0)
        .ok()
        .and_then(|page| page.media_box)
        .filter(|rect| {
            rect.width().is_finite()
                && rect.height().is_finite()
                && rect.width() > 0.0
                && rect.height() > 0.0
        });
    let (default_width, default_height) = match inherited {
        Some(rect) => (rect.width(), rect.height()),
        None => (DEFAULT_WIDTH, DEFAULT_HEIGHT),
    };
    (
        width.unwrap_or(default_width),
        height.unwrap_or(default_height),
    )
}

/// Append the page and write the incremental update.
pub(crate) fn add_text_page(spec: &AddTextPage) -> Result<(), crate::args::Failure> {
    let run = &spec.run;
    let document = open(run)?;
    let (width, height) = page_size(&document, spec.width, spec.height);
    let lines = if let Some(path) = &spec.lines {
        load_json(path, text_lines)?
    } else {
        if spec.texts.len() > MAX_LINES {
            return Err(crate::args::Failure::usage(format!(
                "`--text` may be given at most {MAX_LINES} times"
            )));
        }
        spec.texts
            .iter()
            .enumerate()
            .map(|(index, text)| TextLine {
                text: text.clone(),
                x: MARGIN_X,
                y: height - MARGIN_TOP - index as f64 * spec.size * LINE_SPACING,
                font_size: spec.size,
            })
            .collect()
    };
    let mut edit = MutableDocument::new(document);
    let page_id = edit
        .add_text_page(Rect::new(0.0, 0.0, width, height), &lines)
        .map_err(|error| at(run, error))?;
    let saved = edit.save_incremental().map_err(|error| at(run, error))?;
    std::fs::write(&spec.out, saved).map_err(|error| {
        crate::args::Failure::input(format!(
            "{}: {}: {error}",
            display(run),
            path_text(&spec.out)
        ))
    })?;
    println!(
        "wrote {}: added page object {} {}",
        path_text(&spec.out),
        page_id.number,
        page_id.generation
    );
    Ok(())
}
