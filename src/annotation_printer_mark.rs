//! Printer's mark annotation details (§12.5.6.20, §14.11.3).
//!
//! [`Document::printer_mark_annotations`] reads each `/Subtype /PrinterMark`
//! annotation's `/MN` printer's mark name, `/Rect` and `/AP` appearance entry
//! in `/Annots` order. Authoring lives in
//! [`MutableDocument::add_printer_mark_annotation`](crate::MutableDocument::add_printer_mark_annotation)
//! and the `/MN` setter in
//! [`MutableDocument::set_page_annotation_printer_mark_name`](crate::MutableDocument::set_page_annotation_printer_mark_name).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};
use crate::page::Rect;

const MAX_PRINTER_MARK_NAME: usize = 64;

fn validate_printer_mark_name(name: &str) -> Result<()> {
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

/// One `/PrinterMark` annotation's details (§12.5.6.20).
#[derive(Debug, Clone, PartialEq)]
pub struct PrinterMarkAnnotation {
    /// The annotation object id, when it is indirect.
    pub id: Option<ObjectId>,
    /// The annotation rectangle in page user space.
    pub rect: Rect,
    /// The `/MN` printer's mark name, when present.
    pub name: Option<String>,
    /// Whether the annotation carries an `/AP` appearance dictionary.
    pub has_appearance: bool,
    /// The `/AP /N` normal appearance stream object id, when it is an
    /// indirect stream.
    pub appearance: Option<ObjectId>,
}

impl Document {
    /// Read every `/PrinterMark` annotation on page `index`, in `/Annots`
    /// order.
    ///
    /// Non-`PrinterMark` annotations are skipped. `/MN` accepts a PDF name or
    /// a string and is bounded by the crate's text cap; an absent or null
    /// `/MN` reads as `None` and any other type is refused as malformed. A
    /// non-dictionary `/AP` is refused as malformed; an absent or null `/AP`
    /// reads as no appearance, and an indirect stream `/AP /N` reports its
    /// object id.
    pub fn printer_mark_annotations(&self, index: usize) -> Result<Vec<PrinterMarkAnnotation>> {
        let mut out = Vec::new();
        for (id, dict) in self.annotation_dicts(index)? {
            if dict.subtype() != "PrinterMark" {
                continue;
            }
            let rect = match dict.get(b"Rect") {
                Some(value) => crate::navigate::rect_from_array(self, value)?,
                None => continue,
            };
            let name = match dict.get(b"MN") {
                None => None,
                Some(value) => match self.resolve_shallow(Some(value))? {
                    None | Some(Object::Null) => None,
                    Some(Object::Name(name)) => {
                        let name = crate::caps::bytes(&name)?;
                        validate_printer_mark_name(&name)?;
                        Some(name)
                    }
                    Some(Object::String(text)) => {
                        let name = crate::caps::text(&text)?;
                        validate_printer_mark_name(&name)?;
                        Some(name)
                    }
                    _ => {
                        return Err(Error::malformed(
                            "a PrinterMark annotation /MN must be a name or string",
                        ));
                    }
                },
            };
            let (has_appearance, appearance) = match dict.get(b"AP") {
                None => (false, None),
                Some(value) => match self.resolve_shallow(Some(value))? {
                    None | Some(Object::Null) => (false, None),
                    Some(Object::Dictionary(ap)) => {
                        let appearance = match ap.get(b"N") {
                            Some(Object::Reference(id)) => {
                                match self.resolve_shallow(Some(&Object::Reference(*id)))? {
                                    Some(Object::Stream(_)) => Some(*id),
                                    _ => None,
                                }
                            }
                            _ => None,
                        };
                        (true, appearance)
                    }
                    _ => {
                        return Err(Error::malformed(
                            "a PrinterMark annotation /AP must be a dictionary",
                        ));
                    }
                },
            };
            out.push(PrinterMarkAnnotation {
                id,
                rect,
                name,
                has_appearance,
                appearance,
            });
        }
        Ok(out)
    }
}
