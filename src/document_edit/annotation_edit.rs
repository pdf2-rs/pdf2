//! Page annotation write helpers for the editing overlay.

use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, PdfString};
use alloc::vec::Vec;

impl MutableDocument {
    pub(super) fn editable_page(&self, index: usize) -> Result<(ObjectId, Dictionary)> {
        let page = self.page(index)?;
        let id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to edit"))?;
        let dict = self
            .get_object(id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        Ok((id, dict))
    }

    pub(super) fn page_annotations(&self, dict: &Dictionary) -> Result<Vec<Object>> {
        let Some(value) = dict.get(b"Annots") else {
            return Ok(Vec::new());
        };
        let items = match value {
            Object::Array(items) => items.clone(),
            Object::Reference(_) => match self.resolve(Some(value))? {
                Some(Object::Array(items)) => items,
                Some(Object::Null) | None => Vec::new(),
                _ => return Err(Error::malformed("/Annots must be an array")),
            },
            _ => return Err(Error::malformed("/Annots must be an array")),
        };
        if items.len() > 4096 {
            return Err(Error::TooMany {
                what: "page annotation entries",
                limit: 4096,
            });
        }
        Ok(items)
    }

    pub(super) fn update_annotation(
        &mut self,
        index: usize,
        annotation_index: usize,
        update: impl FnOnce(&mut Dictionary),
    ) -> Result<()> {
        let (page_id, mut page_dict) = self.editable_page(index)?;
        let mut items = self.page_annotations(&page_dict)?;
        if annotation_index >= items.len() {
            return Err(Error::malformed(
                "annotation index is past the last annotation",
            ));
        }
        match items[annotation_index].clone() {
            Object::Reference(id) => {
                let mut dict = self
                    .get_object(id)?
                    .as_dict()
                    .cloned()
                    .ok_or_else(|| Error::malformed("annotation is not a dictionary"))?;
                update(&mut dict);
                self.set_object(id, Object::Dictionary(dict));
            }
            Object::Dictionary(mut dict) => {
                update(&mut dict);
                items[annotation_index] = Object::Dictionary(dict);
                page_dict.insert("Annots", Object::Array(items));
                self.set_object(page_id, Object::Dictionary(page_dict));
            }
            _ => return Err(Error::malformed("annotation is not a dictionary")),
        }
        Ok(())
    }

    /// Add a `/Link` annotation with an explicit destination page.
    pub fn add_link_annotation(
        &mut self,
        index: usize,
        rect: crate::Rect,
        target_page: usize,
    ) -> Result<ObjectId> {
        self.add_link_annotation_with_view(index, rect, target_page, &crate::DestinationView::Fit)
    }

    /// Add a `/Link` annotation with an explicit destination page and view.
    ///
    /// The destination writes the target page reference followed by the view
    /// from `view` (`/Fit`, `/FitH`, `/FitV`, `/FitR` or `/XYZ`); the view's
    /// finite coordinates are checked before anything is added.
    pub fn add_link_annotation_with_view(
        &mut self,
        index: usize,
        rect: crate::Rect,
        target_page: usize,
        view: &crate::DestinationView,
    ) -> Result<ObjectId> {
        let target = self.page(target_page)?;
        let target_id = target
            .id
            .ok_or_else(|| Error::malformed("the target page has no object to link to"))?;
        let destination = link_destination(target_id, view)?;
        let rect = validated_link_rect(rect)?;
        let (page_id, mut page_dict) = self.editable_page(index)?;
        let mut items = self.page_annotations(&page_dict)?;
        if items.len() >= 4096 {
            return Err(Error::TooMany {
                what: "page annotation entries",
                limit: 4096,
            });
        }
        let mut annot = Dictionary::new();
        annot.insert("Type", Object::name("Annot"));
        annot.insert("Subtype", Object::name("Link"));
        annot.insert(
            "Rect",
            Object::Array(alloc::vec![
                Object::Real(rect.x0),
                Object::Real(rect.y0),
                Object::Real(rect.x1),
                Object::Real(rect.y1),
            ]),
        );
        annot.insert(
            "Border",
            Object::Array(alloc::vec![
                Object::Integer(0),
                Object::Integer(0),
                Object::Integer(0),
            ]),
        );
        annot.insert("Dest", destination);
        let annot_id = self.try_add_object(Object::Dictionary(annot))?;
        items.push(Object::Reference(annot_id));
        page_dict.insert("Annots", Object::Array(items));
        self.set_object(page_id, Object::Dictionary(page_dict));
        Ok(annot_id)
    }

    /// Add a `/Link` annotation with a `/URI` action.
    pub fn add_uri_link_annotation(
        &mut self,
        index: usize,
        rect: crate::Rect,
        uri: &str,
    ) -> Result<ObjectId> {
        crate::caps::check_text(uri)?;
        let rect = validated_link_rect(rect)?;
        let (page_id, mut page_dict) = self.editable_page(index)?;
        let mut items = self.page_annotations(&page_dict)?;
        if items.len() >= 4096 {
            return Err(Error::TooMany {
                what: "page annotation entries",
                limit: 4096,
            });
        }
        let mut annot = Dictionary::new();
        annot.insert("Type", Object::name("Annot"));
        annot.insert("Subtype", Object::name("Link"));
        annot.insert(
            "Rect",
            Object::Array(alloc::vec![
                Object::Real(rect.x0),
                Object::Real(rect.y0),
                Object::Real(rect.x1),
                Object::Real(rect.y1),
            ]),
        );
        annot.insert(
            "Border",
            Object::Array(alloc::vec![
                Object::Integer(0),
                Object::Integer(0),
                Object::Integer(0),
            ]),
        );
        let mut action = Dictionary::new();
        action.insert("S", Object::name("URI"));
        let mut text = PdfString::literal(Vec::new());
        text.set_text_value(uri);
        action.insert("URI", Object::String(text));
        annot.insert("A", Object::Dictionary(action));
        let annot_id = self.try_add_object(Object::Dictionary(annot))?;
        items.push(Object::Reference(annot_id));
        page_dict.insert("Annots", Object::Array(items));
        self.set_object(page_id, Object::Dictionary(page_dict));
        Ok(annot_id)
    }

    /// Set or clear one annotation's hidden `/F` flag bit.
    pub fn set_page_annotation_hidden(
        &mut self,
        index: usize,
        annotation_index: usize,
        hidden: bool,
    ) -> Result<()> {
        let current = self.annotation_flags(index, annotation_index)?;
        self.update_annotation(index, annotation_index, |dict| {
            let flags = if hidden { current | 2 } else { current & !2 };
            dict.insert("F", Object::Integer(flags));
        })
    }

    fn annotation_flags(&self, index: usize, annotation_index: usize) -> Result<i64> {
        let page = self.page(index)?;
        let page_id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to edit"))?;
        let page_dict = self
            .get_object(page_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        let items = self.page_annotations(&page_dict)?;
        let Some(entry) = items.get(annotation_index) else {
            return Err(Error::malformed(
                "annotation index is past the last annotation",
            ));
        };
        let object = match entry {
            Object::Reference(id) => self.get_object(*id)?,
            other => other.clone(),
        };
        let dict = object
            .as_dict()
            .ok_or_else(|| Error::malformed("annotation is not a dictionary"))?;
        let Some(value) = dict.get(b"F") else {
            return Ok(0);
        };
        match self.resolve(Some(value))? {
            Some(Object::Integer(flags)) => Ok(flags),
            Some(Object::Null) | None => Ok(0),
            _ => Err(Error::malformed("annotation /F must be an integer")),
        }
    }

    /// Set or clear one annotation's `/Subj` subject string.
    pub fn set_page_annotation_subject(
        &mut self,
        index: usize,
        annotation_index: usize,
        subject: Option<&str>,
    ) -> Result<()> {
        if let Some(text) = subject {
            crate::caps::check_text(text)?;
        }
        self.update_annotation(index, annotation_index, |dict| match subject {
            Some(text) => {
                let mut string = PdfString::literal(Vec::new());
                string.set_text_value(text);
                dict.insert("Subj", Object::String(string));
            }
            None => {
                dict.remove(b"Subj");
            }
        })
    }

    /// Set one annotation's constant `/CA` opacity in the range 0..=1.
    pub fn set_page_annotation_opacity(
        &mut self,
        index: usize,
        annotation_index: usize,
        opacity: f64,
    ) -> Result<()> {
        if !opacity.is_finite() || !(0.0..=1.0).contains(&opacity) {
            return Err(Error::malformed("annotation /CA must be in 0..=1"));
        }
        self.update_annotation(index, annotation_index, |dict| {
            dict.insert("CA", Object::Real(opacity));
        })
    }

    /// Set or clear one annotation's `/T` title string.
    pub fn set_page_annotation_title(
        &mut self,
        index: usize,
        annotation_index: usize,
        title: Option<&str>,
    ) -> Result<()> {
        if let Some(text) = title {
            crate::caps::check_text(text)?;
        }
        self.update_annotation(index, annotation_index, |dict| match title {
            Some(text) => {
                let mut string = PdfString::literal(Vec::new());
                string.set_text_value(text);
                dict.insert("T", Object::String(string));
            }
            None => {
                dict.remove(b"T");
            }
        })
    }

    /// Replace one annotation's `/F` flag bits.
    pub fn set_page_annotation_flags(
        &mut self,
        index: usize,
        annotation_index: usize,
        flags: i64,
    ) -> Result<()> {
        if flags < 0 {
            return Err(Error::malformed("annotation /F must be non-negative"));
        }
        self.update_annotation(index, annotation_index, |dict| {
            dict.insert("F", Object::Integer(flags));
        })
    }

    /// Set or clear one annotation's `/Contents` text.
    pub fn set_page_annotation_contents(
        &mut self,
        index: usize,
        annotation_index: usize,
        contents: Option<&str>,
    ) -> Result<()> {
        if let Some(text) = contents {
            crate::caps::check_text(text)?;
        }
        self.update_annotation(index, annotation_index, |dict| match contents {
            Some(text) => {
                let mut string = PdfString::literal(Vec::new());
                string.set_text_value(text);
                dict.insert("Contents", Object::String(string));
            }
            None => {
                dict.remove(b"Contents");
            }
        })
    }

    /// Set one annotation's stroke or fill `/C` colour.
    ///
    /// The components must be finite and in `0..=1`; they are written as a
    /// three-element `/DeviceRGB` array. Only the dictionary entry changes —
    /// an appearance stream already baked with the old colour is left alone.
    pub fn set_page_annotation_color(
        &mut self,
        index: usize,
        annotation_index: usize,
        color: [f64; 3],
    ) -> Result<()> {
        for component in color {
            if !component.is_finite() || !(0.0..=1.0).contains(&component) {
                return Err(Error::malformed(
                    "annotation colour components must be in 0..=1",
                ));
            }
        }
        self.update_annotation(index, annotation_index, |dict| {
            dict.insert(
                "C",
                Object::Array(alloc::vec![
                    Object::Real(color[0]),
                    Object::Real(color[1]),
                    Object::Real(color[2]),
                ]),
            );
        })
    }

    /// Replace one annotation's `/Rect` with a normalised rectangle.
    pub fn set_page_annotation_rect(
        &mut self,
        index: usize,
        annotation_index: usize,
        rect: crate::Rect,
    ) -> Result<()> {
        let rect = validated_link_rect(rect)?;
        self.update_annotation(index, annotation_index, |dict| {
            dict.insert(
                "Rect",
                Object::Array(alloc::vec![
                    Object::Real(rect.x0),
                    Object::Real(rect.y0),
                    Object::Real(rect.x1),
                    Object::Real(rect.y1),
                ]),
            );
        })
    }

    /// Remove one annotation entry from a page while preserving the others.
    pub fn remove_page_annotation(&mut self, index: usize, annotation_index: usize) -> Result<()> {
        let (page_id, mut dict) = self.editable_page(index)?;
        let mut items = self.page_annotations(&dict)?;
        if annotation_index >= items.len() {
            return Err(Error::malformed(
                "annotation index is past the last annotation",
            ));
        }
        items.remove(annotation_index);
        if items.is_empty() {
            dict.remove(b"Annots");
        } else {
            dict.insert("Annots", Object::Array(items));
        }
        self.set_object(page_id, Object::Dictionary(dict));
        Ok(())
    }

    /// Remove every annotation entry from a page while keeping its other keys.
    pub fn clear_page_annotations(&mut self, index: usize) -> Result<()> {
        let (page_id, mut dict) = self.editable_page(index)?;
        dict.remove(b"Annots");
        self.set_object(page_id, Object::Dictionary(dict));
        Ok(())
    }
}

/// Normalise a link rectangle and refuse non-finite coordinates or extents
/// before an annotation object is added to the overlay.
pub(super) fn validated_link_rect(rect: crate::Rect) -> Result<crate::Rect> {
    if ![rect.x0, rect.y0, rect.x1, rect.y1]
        .iter()
        .all(|value| value.is_finite())
    {
        return Err(Error::malformed("annotation coordinates must be finite"));
    }
    let rect = crate::Rect::new(rect.x0, rect.y0, rect.x1, rect.y1);
    if !rect.width().is_finite() || !rect.height().is_finite() {
        return Err(Error::malformed(
            "annotation rectangle dimensions must be finite",
        ));
    }
    Ok(rect)
}

/// Build the `/Dest` array `[page_ref, <view>...]` for a GoTo link.
fn link_destination(page_id: ObjectId, view: &crate::DestinationView) -> Result<Object> {
    use crate::DestinationView;
    let mut items = alloc::vec![Object::Reference(page_id)];
    match view {
        DestinationView::Fit => items.push(Object::name("Fit")),
        DestinationView::FitHorizontally(top) => {
            items.push(Object::name("FitH"));
            items.push(destination_number(*top)?);
        }
        DestinationView::FitVertically(left) => {
            items.push(Object::name("FitV"));
            items.push(destination_number(*left)?);
        }
        DestinationView::FitRectangle(rect) => {
            items.push(Object::name("FitR"));
            for &value in rect {
                items.push(required_destination_number(value)?);
            }
        }
        DestinationView::Xyz { left, top, zoom } => {
            items.push(Object::name("XYZ"));
            items.push(destination_number(*left)?);
            items.push(destination_number(*top)?);
            items.push(destination_number(*zoom)?);
        }
    }
    Ok(Object::Array(items))
}

fn destination_number(value: Option<f64>) -> Result<Object> {
    match value {
        Some(value) => required_destination_number(value),
        None => Ok(Object::Null),
    }
}

fn required_destination_number(value: f64) -> Result<Object> {
    if !value.is_finite() {
        return Err(Error::malformed("a destination coordinate must be finite"));
    }
    Ok(Object::Real(value))
}
