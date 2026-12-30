//! Authoring `/PrinterMark` annotations (§12.5.6.20, §14.11.3).

use alloc::vec;
use alloc::vec::Vec;

use super::annotation_author::validate_rect;
use super::annotation_build::MAX_PAGE_ANNOTATIONS;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, PdfString};
use crate::page::Rect;

const MAX_PRINTER_MARK_NAME: usize = 64;

pub(super) fn validate_printer_mark_name(name: &str) -> Result<()> {
    if name.is_empty() {
        return Err(Error::malformed("a printer's mark name must not be empty"));
    }
    if name.len() > MAX_PRINTER_MARK_NAME {
        return Err(Error::malformed(
            "a printer's mark name is longer than 64 bytes",
        ));
    }
    if name.chars().any(char::is_control) {
        return Err(Error::malformed(
            "a printer's mark name must not contain control characters",
        ));
    }
    Ok(())
}

fn validate_appearance(edit: &MutableDocument, appearance: ObjectId) -> Result<()> {
    match edit.get_object(appearance)? {
        Object::Stream(_) => Ok(()),
        _ => Err(Error::malformed(
            "a PrinterMark /AP /N appearance must be a stream",
        )),
    }
}

fn printer_mark_dict(
    rect: Rect,
    name: &str,
    contents: Option<&str>,
    appearance: Option<ObjectId>,
) -> Result<Dictionary> {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("Annot"));
    dict.insert("Subtype", Object::name("PrinterMark"));
    dict.insert(
        "Rect",
        Object::Array(vec![
            Object::Real(rect.x0),
            Object::Real(rect.y0),
            Object::Real(rect.x1),
            Object::Real(rect.y1),
        ]),
    );
    dict.insert("F", Object::Integer(4));
    dict.insert("MN", Object::name(name));
    if let Some(text) = contents {
        crate::caps::check_text(text)?;
        let mut string = PdfString::literal(Vec::new());
        string.set_text_value(text);
        dict.insert("Contents", Object::String(string));
    }
    if let Some(id) = appearance {
        let mut ap = Dictionary::new();
        ap.insert("N", Object::Reference(id));
        dict.insert("AP", Object::Dictionary(ap));
    }
    Ok(dict)
}

impl MutableDocument {
    /// Add a `/PrinterMark` annotation over `rect` named `name` (`/MN`).
    ///
    /// `name` must be non-empty, at most 64 bytes and free of control
    /// characters; `contents` (when present) writes `/Contents`. `appearance`
    /// optionally names an existing appearance stream referenced from
    /// `/AP /N`; it must be a stream. The annotation is appended to the page's
    /// `/Annots` array, preserving existing entries, and every refusal leaves
    /// the document unchanged.
    pub fn add_printer_mark_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        name: &str,
        appearance: Option<ObjectId>,
        contents: Option<&str>,
    ) -> Result<ObjectId> {
        let rect = validate_rect(rect)?;
        validate_printer_mark_name(name)?;
        if let Some(id) = appearance {
            validate_appearance(self, id)?;
        }
        let annot = printer_mark_dict(rect, name, contents, appearance)?;
        self.atomic(|edit| {
            let (page_id, mut page_dict) = edit.editable_page(index)?;
            let mut items = edit.page_annotations(&page_dict)?;
            if items.len() >= MAX_PAGE_ANNOTATIONS {
                return Err(Error::TooMany {
                    what: "page annotation entries",
                    limit: MAX_PAGE_ANNOTATIONS,
                });
            }
            let annot_id = edit.try_add_object(Object::Dictionary(annot))?;
            items.push(Object::Reference(annot_id));
            page_dict.insert("Annots", Object::Array(items));
            edit.set_object(page_id, Object::Dictionary(page_dict));
            Ok(annot_id)
        })
    }
}
