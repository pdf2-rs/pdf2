//! Annotation `/Rotate` and `/MK` appearance characteristics authoring
//! (§12.5.2 Table 164).

use alloc::vec::Vec;

use crate::annotation_mk::{AnnotationAppearanceCharacteristics, validate_color};
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, PdfString};

fn validate_rotation(rotation: i64) -> Result<()> {
    if !rotation.rem_euclid(90).eq(&0) {
        return Err(Error::malformed(
            "annotation rotation must be a multiple of 90",
        ));
    }
    Ok(())
}

fn color_array(color: &[f64]) -> Object {
    Object::Array(color.iter().map(|value| Object::Real(*value)).collect())
}

fn pdf_string(text: &str) -> Result<Object> {
    crate::caps::check_text(text)?;
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(text);
    Ok(Object::String(string))
}

impl MutableDocument {
    /// Set or clear one annotation's `/Rotate` rotation in degrees clockwise
    /// about the top-left of its rectangle (§12.5.2 Table 164).
    ///
    /// The value must be a multiple of 90; `None` removes `/Rotate`.
    pub fn set_page_annotation_rotation(
        &mut self,
        index: usize,
        annotation_index: usize,
        rotation: Option<i64>,
    ) -> Result<()> {
        if let Some(rotation) = rotation {
            validate_rotation(rotation)?;
        }
        self.update_annotation(index, annotation_index, |dict| match rotation {
            Some(rotation) => {
                dict.insert("Rotate", Object::Integer(rotation));
            }
            None => {
                dict.remove(b"Rotate");
            }
        })
    }

    /// Set or clear one annotation's `/MK` appearance characteristics
    /// (§12.5.2 Table 164).
    ///
    /// The rotation must be a multiple of 90 and colour components in
    /// `0..=1` (0, 1, 3 or 4 entries); `None` removes `/MK`. Unmodelled
    /// `/MK` entries are preserved when setting.
    pub fn set_page_annotation_appearance_characteristics(
        &mut self,
        index: usize,
        annotation_index: usize,
        characteristics: Option<&AnnotationAppearanceCharacteristics>,
    ) -> Result<()> {
        let Some(characteristics) = characteristics else {
            return self.update_annotation(index, annotation_index, |dict| {
                dict.remove(b"MK");
            });
        };
        if let Some(rotation) = characteristics.rotation {
            validate_rotation(rotation)?;
        }
        if let Some(color) = &characteristics.border_color {
            validate_color(color)?;
        }
        if let Some(color) = &characteristics.background_color {
            validate_color(color)?;
        }
        if let Some(caption) = &characteristics.caption {
            crate::caps::check_text(caption)?;
        }
        let rotation = characteristics.rotation.map(Object::Integer);
        let border = characteristics
            .border_color
            .as_ref()
            .map(|color| color_array(color));
        let background = characteristics
            .background_color
            .as_ref()
            .map(|color| color_array(color));
        let caption = match &characteristics.caption {
            Some(text) => Some(pdf_string(text)?),
            None => None,
        };
        let (page_id, mut page_dict) = self.editable_page(index)?;
        let mut items = self.page_annotations(&page_dict)?;
        let item = items
            .get(annotation_index)
            .cloned()
            .ok_or_else(|| Error::malformed("annotation index is past the last annotation"))?;
        let (id, mut dict) = match item {
            Object::Reference(id) => {
                let dict = self
                    .get_object(id)?
                    .as_dict()
                    .cloned()
                    .ok_or_else(|| Error::malformed("annotation is not a dictionary"))?;
                (Some(id), dict)
            }
            Object::Dictionary(dict) => (None, dict),
            _ => return Err(Error::malformed("annotation is not a dictionary")),
        };
        let mut mk = match dict.get(b"MK").cloned() {
            None | Some(Object::Null) => Dictionary::new(),
            Some(value) => match self.resolve(Some(&value))? {
                None | Some(Object::Null) => Dictionary::new(),
                Some(Object::Dictionary(mk)) => mk,
                _ => return Err(Error::malformed("annotation /MK must be a dictionary")),
            },
        };
        for key in [b"R".as_slice(), b"BC", b"BG", b"CA"] {
            mk.remove(key);
        }
        if let Some(rotation) = rotation {
            mk.insert("R", rotation);
        }
        if let Some(border) = border {
            mk.insert("BC", border);
        }
        if let Some(background) = background {
            mk.insert("BG", background);
        }
        if let Some(caption) = caption {
            mk.insert("CA", caption);
        }
        if mk.entries().is_empty() {
            dict.remove(b"MK");
        } else {
            dict.insert("MK", Object::Dictionary(mk));
        }
        match id {
            Some(id) => self.set_object(id, Object::Dictionary(dict)),
            None => {
                items[annotation_index] = Object::Dictionary(dict);
                page_dict.insert("Annots", Object::Array(items));
                self.set_object(page_id, Object::Dictionary(page_dict));
            }
        }
        Ok(())
    }
}
