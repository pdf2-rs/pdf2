//! Authoring `/Screen` annotations with an empty form appearance
//! (§12.5.6.17, Table 190).

use alloc::vec;
use alloc::vec::Vec;

use super::annotation_author::validate_rect;
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, PdfString};
use crate::page::Rect;

fn text_object(text: &str) -> Result<Object> {
    crate::caps::check_text(text)?;
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(text);
    Ok(Object::String(string))
}

fn screen_dict(rect: Rect, title: Option<&str>, contents: Option<&str>) -> Result<Dictionary> {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("Annot"));
    dict.insert("Subtype", Object::name("Screen"));
    dict.insert(
        "Rect",
        Object::Array(vec![
            Object::Real(rect.x0),
            Object::Real(rect.y0),
            Object::Real(rect.x1),
            Object::Real(rect.y1),
        ]),
    );
    dict.insert("F", Object::Integer(0));
    if let Some(title) = title {
        dict.insert("T", text_object(title)?);
    }
    if let Some(contents) = contents {
        dict.insert("Contents", text_object(contents)?);
    }
    Ok(dict)
}

fn require_screen(edit: &MutableDocument, index: usize, annotation_index: usize) -> Result<()> {
    let (_, page_dict) = edit.editable_page(index)?;
    let items = edit.page_annotations(&page_dict)?;
    let entry = items.get(annotation_index).cloned();
    let dict = match entry {
        Some(Object::Reference(id)) => edit.get_object(id)?.as_dict().cloned(),
        Some(Object::Dictionary(dict)) => Some(dict),
        _ => None,
    };
    let subtype = match dict.as_ref().and_then(|dict| dict.get(b"Subtype")).cloned() {
        Some(value) => ObjectSource::resolve(edit, Some(&value))?,
        None => None,
    };
    if subtype
        .and_then(|value| value.as_name().map(|name| name.to_vec()))
        .as_deref()
        != Some(&b"Screen"[..])
    {
        return Err(Error::malformed(
            "the selected annotation is not a Screen annotation",
        ));
    }
    Ok(())
}

impl MutableDocument {
    /// Add a `/Screen` annotation covering `rect` with an empty form
    /// appearance (`/AP /N` with `/BBox [0 0 width height]` and no drawing
    /// operators).
    ///
    /// `/F` is written as 0; `title` and `contents` write `/T` and `/Contents`
    /// when present. The rectangle must be finite with positive width and
    /// height, and text over the crate's text cap is refused before anything
    /// is added.
    pub fn add_screen_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        title: Option<&str>,
        contents: Option<&str>,
    ) -> Result<ObjectId> {
        let rect = validate_rect(rect)?;
        let annot = screen_dict(rect, title, contents)?;
        self.form_annotation(
            index,
            annot,
            rect.width(),
            rect.height(),
            Vec::new(),
            Dictionary::new(),
        )
    }

    /// Set or clear one `/Screen` annotation's `/T` title string.
    ///
    /// `None` removes `/T`; every other annotation key is preserved.
    pub fn set_screen_annotation_title(
        &mut self,
        index: usize,
        annotation_index: usize,
        title: Option<&str>,
    ) -> Result<()> {
        let value = match title {
            Some(text) => Some(text_object(text)?),
            None => None,
        };
        require_screen(self, index, annotation_index)?;
        self.update_annotation(index, annotation_index, |dict| match &value {
            Some(value) => {
                dict.insert("T", value.clone());
            }
            None => {
                dict.remove(b"T");
            }
        })
    }

    /// Set or clear one `/Screen` annotation's `/Contents` text.
    ///
    /// `None` removes `/Contents`; every other annotation key is preserved.
    pub fn set_screen_annotation_contents(
        &mut self,
        index: usize,
        annotation_index: usize,
        contents: Option<&str>,
    ) -> Result<()> {
        let value = match contents {
            Some(text) => Some(text_object(text)?),
            None => None,
        };
        require_screen(self, index, annotation_index)?;
        self.update_annotation(index, annotation_index, |dict| match &value {
            Some(value) => {
                dict.insert("Contents", value.clone());
            }
            None => {
                dict.remove(b"Contents");
            }
        })
    }
}
