//! Authoring `/Sound` annotations (§12.5.6.16, Table 189).

use alloc::vec;

use super::annotation_author::validate_rect;
use super::annotation_build::BuiltAnnotation;
use super::text_object;
use crate::action_sound::validate_sound_stream;
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Rect;

fn sound_name(name: &str) -> Result<Object> {
    if !crate::annotation_sound::SOUND_ANNOTATION_ICONS.contains(&name) {
        return Err(Error::malformed(
            "a Sound annotation /Name must be Speaker or Mic",
        ));
    }
    Ok(Object::name(name))
}

fn sound_dict(
    rect: Rect,
    sound: ObjectId,
    name: Option<Object>,
    title: Option<&str>,
    contents: Option<&str>,
) -> Result<Dictionary> {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("Annot"));
    dict.insert("Subtype", Object::name("Sound"));
    dict.insert(
        "Rect",
        Object::Array(vec![
            Object::Real(rect.x0),
            Object::Real(rect.y0),
            Object::Real(rect.x1),
            Object::Real(rect.y1),
        ]),
    );
    dict.insert("Sound", Object::Reference(sound));
    dict.insert("F", Object::Integer(0));
    if let Some(name) = name {
        dict.insert("Name", name);
    }
    if let Some(title) = title {
        dict.insert("T", text_object(title)?);
    }
    if let Some(contents) = contents {
        dict.insert("Contents", text_object(contents)?);
    }
    Ok(dict)
}

fn require_sound(edit: &MutableDocument, index: usize, annotation_index: usize) -> Result<()> {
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
        != Some(&b"Sound"[..])
    {
        return Err(Error::malformed(
            "the selected annotation is not a Sound annotation",
        ));
    }
    Ok(())
}

impl MutableDocument {
    /// Add a `/Sound` annotation covering `rect` that plays the sound stream
    /// `sound`.
    ///
    /// The stream must already exist and satisfy Table 294 (`/Type /Sound`
    /// with valid `/R`, `/C` and `/B`). `/F` is written as 0; `name` writes
    /// `/Name` as `Speaker` or `Mic` when present, and `title` and `contents`
    /// write `/T` and `/Contents` when present. The rectangle must be finite
    /// with positive width and height, and text over the crate's text cap is
    /// refused before anything is added.
    pub fn add_sound_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        sound: ObjectId,
        name: Option<&str>,
        title: Option<&str>,
        contents: Option<&str>,
    ) -> Result<ObjectId> {
        let rect = validate_rect(rect)?;
        validate_sound_stream(self, sound)?;
        let name = match name {
            Some(name) => Some(sound_name(name)?),
            None => None,
        };
        let dict = sound_dict(rect, sound, name, title, contents)?;
        self.built_annotation(
            index,
            BuiltAnnotation {
                dict,
                appearance: None,
            },
        )
    }

    /// Set or clear one `/Sound` annotation's `/Name` icon (`Speaker` or
    /// `Mic`).
    ///
    /// `None` removes `/Name`; every other annotation key is preserved.
    pub fn set_sound_annotation_name(
        &mut self,
        index: usize,
        annotation_index: usize,
        name: Option<&str>,
    ) -> Result<()> {
        let value = match name {
            Some(name) => Some(sound_name(name)?),
            None => None,
        };
        require_sound(self, index, annotation_index)?;
        self.update_annotation(index, annotation_index, |dict| match &value {
            Some(value) => {
                dict.insert("Name", value.clone());
            }
            None => {
                dict.remove(b"Name");
            }
        })
    }

    /// Replace one `/Sound` annotation's `/Sound` stream reference.
    ///
    /// The stream must already exist and satisfy Table 294; every other
    /// annotation key is preserved.
    pub fn set_sound_annotation_sound(
        &mut self,
        index: usize,
        annotation_index: usize,
        sound: ObjectId,
    ) -> Result<()> {
        validate_sound_stream(self, sound)?;
        require_sound(self, index, annotation_index)?;
        self.update_annotation(index, annotation_index, |dict| {
            dict.insert("Sound", Object::Reference(sound));
        })
    }

    /// Set or clear one `/Sound` annotation's `/T` title string.
    ///
    /// `None` removes `/T`; every other annotation key is preserved.
    pub fn set_sound_annotation_title(
        &mut self,
        index: usize,
        annotation_index: usize,
        title: Option<&str>,
    ) -> Result<()> {
        let value = match title {
            Some(text) => Some(text_object(text)?),
            None => None,
        };
        require_sound(self, index, annotation_index)?;
        self.update_annotation(index, annotation_index, |dict| match &value {
            Some(value) => {
                dict.insert("T", value.clone());
            }
            None => {
                dict.remove(b"T");
            }
        })
    }

    /// Set or clear one `/Sound` annotation's `/Contents` text.
    ///
    /// `None` removes `/Contents`; every other annotation key is preserved.
    pub fn set_sound_annotation_contents(
        &mut self,
        index: usize,
        annotation_index: usize,
        contents: Option<&str>,
    ) -> Result<()> {
        let value = match contents {
            Some(text) => Some(text_object(text)?),
            None => None,
        };
        require_sound(self, index, annotation_index)?;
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
