//! Annotation-authoring commands: add links, add annotations, remove, clear and flatten.

use std::path::Path;

use pdf2::{MutableDocument, ObjectId, Rect, WatermarkProperties};

use crate::args::{Failure, Run, Selection};
use crate::args_annotations::{AddAnnotation, AnnotationKind, ClearAnnotations, RemoveAnnotation};
use crate::args_flatten::FlattenAnnotations;
use crate::args_links::{AddLink, LinkTarget};
use crate::commands::{at, display, open, path_text};
use crate::json;

/// Font size drawn by `add-annotation --kind freetext`.
const FREETEXT_FONT_SIZE: f64 = 12.0;
/// Stroke width used by square, circle and line annotations.
const STROKE_WIDTH: f64 = 1.0;

/// `add-link`: add a URI or GoTo link annotation and write the incremental copy.
pub fn add_link(spec: &AddLink) -> Result<(), Failure> {
    let page_index = spec.page - 1;
    let mut edit = MutableDocument::new(open(&spec.run)?);
    let rect = rect_of(spec.rect);
    let result = match &spec.target {
        LinkTarget::Uri(uri) => edit.add_uri_link_annotation(page_index, rect, uri),
        LinkTarget::Destination { page, view } => {
            edit.add_link_annotation_with_view(page_index, rect, page - 1, view)
        }
        LinkTarget::NamedDestination(name) => {
            edit.add_named_destination_link_annotation(page_index, rect, name)
        }
    };
    let id = result.map_err(|error| at(&spec.run, error))?;
    save_and_write(&edit, &spec.run, &spec.out)?;
    if spec.run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"page\":{},\"object\":{},\"subtype\":\"Link\"}}",
            json::string(&display(&spec.run)),
            json::string(&path_text(&spec.out)),
            spec.page,
            json::string(&object_text(id)),
        );
    } else {
        println!(
            "wrote {}: added Link annotation {} on page {}",
            path_text(&spec.out),
            object_text(id),
            spec.page
        );
    }
    Ok(())
}

/// `add-annotation`: add a markup, text, shape or line annotation.
pub fn add_annotation(spec: &AddAnnotation) -> Result<(), Failure> {
    let page_index = spec.page - 1;
    let document = open(&spec.run)?;
    let needs_index = spec.title.is_some()
        || spec.subject.is_some()
        || spec.opacity.is_some()
        || spec.unique_name.is_some()
        || spec.modified.is_some()
        || spec.created.is_some()
        || spec.blend_mode.is_some()
        || spec.interior_color.is_some()
        || spec.border_style.is_some()
        || spec.border_width.is_some()
        || spec.icon.is_some()
        || (spec.open && spec.kind == AnnotationKind::Text)
        || {
            spec.contents.is_some()
                && matches!(
                    spec.kind,
                    AnnotationKind::Square | AnnotationKind::Circle | AnnotationKind::Line
                )
        };
    let annotation_index = if needs_index {
        Some(raw_annotation_count(&document, page_index).map_err(|error| at(&spec.run, error))?)
    } else {
        None
    };
    let mut edit = MutableDocument::new(document);
    let color = spec.color.unwrap_or_else(|| default_color(spec.kind));
    let contents = spec.contents.as_deref().unwrap_or("");
    let result = match spec.kind {
        AnnotationKind::Highlight => edit.add_highlight_annotation(
            page_index,
            rect_of(spec.rect),
            color,
            spec.contents.as_deref(),
        ),
        AnnotationKind::Underline => edit.add_underline_annotation(
            page_index,
            rect_of(spec.rect),
            color,
            spec.contents.as_deref(),
        ),
        AnnotationKind::StrikeOut => edit.add_strikeout_annotation(
            page_index,
            rect_of(spec.rect),
            color,
            spec.contents.as_deref(),
        ),
        AnnotationKind::Text => {
            edit.add_text_annotation(page_index, rect_of(spec.rect), contents, color)
        }
        AnnotationKind::FreeText => edit.add_free_text_annotation(
            page_index,
            rect_of(spec.rect),
            contents,
            FREETEXT_FONT_SIZE,
            color,
        ),
        AnnotationKind::Square => {
            edit.add_square_annotation(page_index, rect_of(spec.rect), color, None, STROKE_WIDTH)
        }
        AnnotationKind::Circle => {
            edit.add_circle_annotation(page_index, rect_of(spec.rect), color, None, STROKE_WIDTH)
        }
        AnnotationKind::Line => edit.add_line_annotation(
            page_index,
            (spec.rect[0], spec.rect[1]),
            (spec.rect[2], spec.rect[3]),
            color,
            STROKE_WIDTH,
        ),
        AnnotationKind::Squiggly => edit.add_squiggly_annotation(
            page_index,
            rect_of(spec.rect),
            color,
            spec.contents.as_deref(),
        ),
        AnnotationKind::Caret => edit.add_caret_annotation(
            page_index,
            rect_of(spec.rect),
            color,
            spec.contents.as_deref(),
        ),
        AnnotationKind::Redact => edit.add_redact_annotation(
            page_index,
            rect_of(spec.rect),
            color,
            spec.contents.as_deref(),
        ),
        AnnotationKind::Popup => {
            let parent = spec
                .parent
                .ok_or_else(|| Failure::usage("`--kind popup` needs `--parent <n>`"))?;
            edit.add_popup_annotation(page_index, parent - 1, rect_of(spec.rect), spec.open)
        }
        AnnotationKind::Watermark => {
            let properties = WatermarkProperties {
                opacity: spec.opacity.unwrap_or(1.0),
                ..WatermarkProperties::default()
            };
            edit.add_watermark_annotation(
                page_index,
                rect_of(spec.rect),
                contents,
                color,
                &properties,
            )
        }
    };
    let id = result.map_err(|error| at(&spec.run, error))?;
    if let Some(index) = annotation_index {
        if let Some(title) = spec.title.as_deref() {
            edit.set_page_annotation_title(page_index, index, Some(title))
                .map_err(|error| at(&spec.run, error))?;
        }
        if let Some(subject) = spec.subject.as_deref() {
            edit.set_page_annotation_subject(page_index, index, Some(subject))
                .map_err(|error| at(&spec.run, error))?;
        }
        if let Some(opacity) = spec.opacity {
            edit.set_page_annotation_opacity(page_index, index, opacity)
                .map_err(|error| at(&spec.run, error))?;
        }
        if let Some(name) = spec.unique_name.as_deref() {
            edit.set_page_annotation_unique_name(page_index, index, Some(name))
                .map_err(|error| at(&spec.run, error))?;
        }
        if let Some(date) = spec.modified.as_deref() {
            edit.set_page_annotation_modification_date(page_index, index, Some(date))
                .map_err(|error| at(&spec.run, error))?;
        }
        if let Some(date) = spec.created.as_deref() {
            edit.set_page_annotation_creation_date(page_index, index, Some(date))
                .map_err(|error| at(&spec.run, error))?;
        }
        if let Some(mode) = spec.blend_mode.as_deref() {
            edit.set_page_annotation_blend_mode(page_index, index, Some(mode))
                .map_err(|error| at(&spec.run, error))?;
        }
        if let Some(color) = spec.interior_color {
            edit.set_page_annotation_interior_color(page_index, index, Some(color))
                .map_err(|error| at(&spec.run, error))?;
        }
        if spec.border_style.is_some() || spec.border_width.is_some() {
            let style = pdf2::AnnotationBorderStyle {
                width: spec.border_width.unwrap_or(1.0),
                style: spec.border_style.clone().unwrap_or_else(|| "S".to_owned()),
                dashes: Vec::new(),
            };
            edit.set_page_annotation_border_style(page_index, index, Some(&style))
                .map_err(|error| at(&spec.run, error))?;
        }
        if let Some(contents) = spec.contents.as_deref()
            && matches!(
                spec.kind,
                AnnotationKind::Square | AnnotationKind::Circle | AnnotationKind::Line
            )
        {
            edit.set_page_annotation_contents(page_index, index, Some(contents))
                .map_err(|error| at(&spec.run, error))?;
        }
        if spec.kind == AnnotationKind::Text && (spec.icon.is_some() || spec.open) {
            let state = pdf2::TextAnnotationState {
                icon: spec.icon.clone().unwrap_or_else(|| "Note".to_owned()),
                open: spec.open,
            };
            edit.set_text_annotation_state(page_index, index, Some(&state))
                .map_err(|error| at(&spec.run, error))?;
        }
    }
    save_and_write(&edit, &spec.run, &spec.out)?;
    let subtype = spec.kind.subtype();
    if spec.run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"page\":{},\"object\":{},\"subtype\":{}}}",
            json::string(&display(&spec.run)),
            json::string(&path_text(&spec.out)),
            spec.page,
            json::string(&object_text(id)),
            json::string(subtype),
        );
    } else {
        println!(
            "wrote {}: added {subtype} annotation {} on page {}",
            path_text(&spec.out),
            object_text(id),
            spec.page
        );
    }
    Ok(())
}

/// `remove-annotation`: remove one annotation by one-based page index.
pub fn remove_annotation(spec: &RemoveAnnotation) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(&spec.run)?);
    edit.remove_page_annotation(spec.page - 1, spec.index - 1)
        .map_err(|error| at(&spec.run, error))?;
    save_and_write(&edit, &spec.run, &spec.out)?;
    if spec.run.json {
        println!(
            "{{\"file\":{},\"out\":{},\"page\":{},\"index\":{}}}",
            json::string(&display(&spec.run)),
            json::string(&path_text(&spec.out)),
            spec.page,
            spec.index,
        );
    } else {
        println!(
            "wrote {}: removed annotation {} on page {}",
            path_text(&spec.out),
            spec.index,
            spec.page
        );
    }
    Ok(())
}

/// `clear-annotations`: remove every annotation from one page or every page.
pub fn clear_annotations(spec: &ClearAnnotations) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(&spec.run)?);
    let pages = match spec.selection {
        Selection::Page(page) => {
            edit.clear_page_annotations(page - 1)
                .map_err(|error| at(&spec.run, error))?;
            1
        }
        Selection::All => {
            let count = edit.page_count().map_err(|error| at(&spec.run, error))?;
            for page in 0..count {
                edit.clear_page_annotations(page)
                    .map_err(|error| at(&spec.run, error))?;
            }
            count
        }
    };
    save_and_write(&edit, &spec.run, &spec.out)?;
    if spec.run.json {
        match spec.selection {
            Selection::Page(page) => println!(
                "{{\"file\":{},\"out\":{},\"page\":{}}}",
                json::string(&display(&spec.run)),
                json::string(&path_text(&spec.out)),
                page,
            ),
            Selection::All => println!(
                "{{\"file\":{},\"out\":{},\"pages\":{pages}}}",
                json::string(&display(&spec.run)),
                json::string(&path_text(&spec.out)),
            ),
        }
    } else {
        match spec.selection {
            Selection::Page(page) => println!(
                "wrote {}: cleared annotations on page {page}",
                path_text(&spec.out)
            ),
            Selection::All => println!(
                "wrote {}: cleared annotations on {pages} page(s)",
                path_text(&spec.out)
            ),
        }
    }
    Ok(())
}

/// `flatten-annotations`: fold visible annotation appearances into page content.
pub fn flatten_annotations(spec: &FlattenAnnotations) -> Result<(), Failure> {
    let mut edit = MutableDocument::new(open(&spec.run)?);
    let (pages, flattened) = match spec.selection {
        Selection::Page(page) => {
            let flattened = edit
                .flatten_page_annotations(page - 1)
                .map_err(|error| at(&spec.run, error))?;
            (1, flattened)
        }
        Selection::All => {
            let pages = edit.page_count().map_err(|error| at(&spec.run, error))?;
            let flattened = edit
                .flatten_all_annotations()
                .map_err(|error| at(&spec.run, error))?;
            (pages, flattened)
        }
    };
    save_and_write(&edit, &spec.run, &spec.out)?;
    if spec.run.json {
        match spec.selection {
            Selection::Page(page) => println!(
                "{{\"file\":{},\"out\":{},\"page\":{page},\"flattened\":{flattened}}}",
                json::string(&display(&spec.run)),
                json::string(&path_text(&spec.out)),
            ),
            Selection::All => println!(
                "{{\"file\":{},\"out\":{},\"pages\":{pages},\"flattened\":{flattened}}}",
                json::string(&display(&spec.run)),
                json::string(&path_text(&spec.out)),
            ),
        }
    } else {
        match spec.selection {
            Selection::Page(page) => println!(
                "wrote {}: flattened {flattened} annotation(s) on page {page}",
                path_text(&spec.out)
            ),
            Selection::All => println!(
                "wrote {}: flattened {flattened} annotation(s) on {pages} page(s)",
                path_text(&spec.out)
            ),
        }
    }
    Ok(())
}

/// Count the raw `/Annots` entries on one page. The annotation setters index
/// the page's `/Annots` array, including entries `annotations_on` skips as
/// malformed, so the position of a newly appended annotation is this length.
fn raw_annotation_count(document: &pdf2::Document, page_index: usize) -> pdf2::Result<usize> {
    let Some(page_id) = document.page(page_index)?.id else {
        return Ok(0);
    };
    let Some(page) = document.get_object(page_id)?.as_dict().cloned() else {
        return Ok(0);
    };
    let Some(annots) = page.get(b"Annots") else {
        return Ok(0);
    };
    let items = match annots {
        pdf2::Object::Array(items) => items.clone(),
        pdf2::Object::Reference(id) => match document.get_object(*id)? {
            pdf2::Object::Array(items) => items,
            pdf2::Object::Null => Vec::new(),
            _ => return Err(pdf2::Error::malformed("/Annots must be an array")),
        },
        pdf2::Object::Null => Vec::new(),
        _ => return Err(pdf2::Error::malformed("/Annots must be an array")),
    };
    Ok(items.len())
}

fn rect_of(values: [f64; 4]) -> Rect {
    Rect::new(values[0], values[1], values[2], values[3])
}

fn default_color(kind: AnnotationKind) -> [f64; 3] {
    match kind {
        AnnotationKind::Highlight | AnnotationKind::Text => [1.0, 1.0, 0.0],
        AnnotationKind::Underline | AnnotationKind::StrikeOut | AnnotationKind::Squiggly => {
            [1.0, 0.0, 0.0]
        }
        AnnotationKind::FreeText
        | AnnotationKind::Square
        | AnnotationKind::Circle
        | AnnotationKind::Line
        | AnnotationKind::Caret
        | AnnotationKind::Redact
        | AnnotationKind::Popup => [0.0, 0.0, 0.0],
        AnnotationKind::Watermark => [0.8, 0.0, 0.0],
    }
}

fn object_text(id: ObjectId) -> String {
    format!("{} {}", id.number, id.generation)
}

fn save_and_write(edit: &MutableDocument, run: &Run, out: &Path) -> Result<(), Failure> {
    let saved = edit.save_incremental().map_err(|error| at(run, error))?;
    std::fs::write(out, saved)
        .map_err(|error| Failure::input(format!("{}: {}: {error}", display(run), path_text(out))))
}
