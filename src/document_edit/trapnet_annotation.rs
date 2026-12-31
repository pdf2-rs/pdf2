//! Authoring `/TrapNet` annotations (§12.5.6.21, Table 366/403).

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::annotation_author::validate_rect;
use crate::annotation_trapnet::{MAX_TRAPNET_DATE, MAX_TRAPNET_ENTRIES, TrapNetProperties};
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, PdfString};
use crate::page::Rect;

fn validate_trapnet_date(text: &str) -> Result<()> {
    if text.len() > MAX_TRAPNET_DATE {
        return Err(Error::TooMany {
            what: "a TrapNet annotation /LastModified date",
            limit: MAX_TRAPNET_DATE,
        });
    }
    crate::date::PdfDate::parse(text)?;
    Ok(())
}

fn validate_trapnet_state(state: &str) -> Result<()> {
    if state.is_empty() {
        return Err(Error::malformed(
            "a TrapNet annotation /AnnotStates name must not be empty",
        ));
    }
    if state.len() > crate::caps::MAX_TEXT_BYTES {
        return Err(Error::TooMany {
            what: "a name-key string",
            limit: crate::caps::MAX_TEXT_BYTES,
        });
    }
    if state.chars().any(char::is_control) {
        return Err(Error::malformed(
            "a TrapNet annotation /AnnotStates name must not contain control characters",
        ));
    }
    Ok(())
}

fn date_object(date: &str) -> Result<Object> {
    validate_trapnet_date(date)?;
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(date);
    Ok(Object::String(string))
}

fn references_object(
    edit: &MutableDocument,
    ids: &[ObjectId],
    what: &'static str,
) -> Result<Vec<Object>> {
    if ids.len() > MAX_TRAPNET_ENTRIES {
        return Err(Error::TooMany {
            what: "TrapNet annotation entries",
            limit: MAX_TRAPNET_ENTRIES,
        });
    }
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        edit.get_object(*id).map_err(|_| Error::malformed(what))?;
        out.push(Object::Reference(*id));
    }
    Ok(out)
}

fn font_fauxing_object(edit: &MutableDocument, ids: &[ObjectId]) -> Result<Vec<Object>> {
    if ids.len() > MAX_TRAPNET_ENTRIES {
        return Err(Error::TooMany {
            what: "TrapNet annotation entries",
            limit: MAX_TRAPNET_ENTRIES,
        });
    }
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        let is_dict = edit
            .get_object(*id)
            .ok()
            .and_then(|object| object.as_dict().cloned())
            .is_some();
        if !is_dict {
            return Err(Error::malformed(
                "a TrapNet /FontFauxing entry must reference a font dictionary",
            ));
        }
        out.push(Object::Reference(*id));
    }
    Ok(out)
}

fn annot_states_object(states: &[Option<String>]) -> Result<Vec<Object>> {
    if states.len() > MAX_TRAPNET_ENTRIES {
        return Err(Error::TooMany {
            what: "TrapNet annotation entries",
            limit: MAX_TRAPNET_ENTRIES,
        });
    }
    let mut out = Vec::with_capacity(states.len());
    for state in states {
        match state {
            Some(state) => {
                validate_trapnet_state(state)?;
                out.push(Object::Name(state.as_bytes().to_vec()));
            }
            None => out.push(Object::Null),
        }
    }
    Ok(out)
}

fn trapnet_entries(
    edit: &MutableDocument,
    properties: &TrapNetProperties,
) -> Result<Vec<(&'static str, Object)>> {
    let mut entries = Vec::new();
    if let Some(date) = &properties.last_modified {
        entries.push(("LastModified", date_object(date)?));
    }
    if !properties.version.is_empty() {
        entries.push((
            "Version",
            Object::Array(references_object(
                edit,
                &properties.version,
                "a TrapNet /Version entry must reference an existing object",
            )?),
        ));
    }
    if !properties.annot_states.is_empty() {
        entries.push((
            "AnnotStates",
            Object::Array(annot_states_object(&properties.annot_states)?),
        ));
    }
    if !properties.font_fauxing.is_empty() {
        entries.push((
            "FontFauxing",
            Object::Array(font_fauxing_object(edit, &properties.font_fauxing)?),
        ));
    }
    Ok(entries)
}

fn trapnet_dict(rect: Rect, entries: Vec<(&'static str, Object)>) -> Dictionary {
    let mut dict = Dictionary::new();
    dict.insert("Type", Object::name("Annot"));
    dict.insert("Subtype", Object::name("TrapNet"));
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
    for (key, value) in entries {
        dict.insert(key, value);
    }
    dict
}

fn require_trapnet(edit: &MutableDocument, index: usize, annotation_index: usize) -> Result<()> {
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
        != Some(&b"TrapNet"[..])
    {
        return Err(Error::malformed(
            "the selected annotation is not a TrapNet annotation",
        ));
    }
    Ok(())
}

impl MutableDocument {
    /// Add a `/TrapNet` annotation over `rect` carrying `properties`.
    ///
    /// The rectangle must be finite with positive width and height.
    /// `/LastModified` must be a valid PDF date of at most 64 bytes;
    /// `/Version` and `/FontFauxing` entries must reference existing objects
    /// (font dictionaries for `/FontFauxing`); `/AnnotStates` entries must be
    /// non-empty control-free name strings (or `None` for a null entry), and
    /// every array is capped at 4096 entries. The annotation is appended to
    /// the page's `/Annots` array, preserving existing entries, and every
    /// refusal leaves the document unchanged.
    pub fn add_trapnet_annotation(
        &mut self,
        index: usize,
        rect: Rect,
        properties: &TrapNetProperties,
    ) -> Result<ObjectId> {
        let rect = validate_rect(rect)?;
        let entries = trapnet_entries(self, properties)?;
        let annot = trapnet_dict(rect, entries);
        self.atomic(|edit| {
            let (page_id, mut page_dict) = edit.editable_page(index)?;
            let mut items = edit.page_annotations(&page_dict)?;
            if items.len() >= super::annotation_build::MAX_PAGE_ANNOTATIONS {
                return Err(Error::TooMany {
                    what: "page annotation entries",
                    limit: super::annotation_build::MAX_PAGE_ANNOTATIONS,
                });
            }
            let annot_id = edit.try_add_object(Object::Dictionary(annot))?;
            items.push(Object::Reference(annot_id));
            page_dict.insert("Annots", Object::Array(items));
            edit.set_object(page_id, Object::Dictionary(page_dict));
            Ok(annot_id)
        })
    }

    /// Replace or clear one `/TrapNet` annotation's trapping entries.
    ///
    /// `Some(properties)` rewrites `/LastModified`, `/Version`, `/AnnotStates`
    /// and `/FontFauxing` from `properties` (omitting empty entries); `None`
    /// removes those four keys. Unrelated annotation keys are preserved, the
    /// target must be a `/TrapNet` annotation, and validation happens before
    /// the annotation changes.
    pub fn set_page_annotation_trapnet(
        &mut self,
        index: usize,
        annotation_index: usize,
        properties: Option<&TrapNetProperties>,
    ) -> Result<()> {
        let entries = match properties {
            Some(properties) => Some(trapnet_entries(self, properties)?),
            None => None,
        };
        require_trapnet(self, index, annotation_index)?;
        self.update_annotation(index, annotation_index, |dict| {
            for key in [
                b"LastModified".as_slice(),
                b"Version",
                b"AnnotStates",
                b"FontFauxing",
            ] {
                dict.remove(key);
            }
            if let Some(entries) = &entries {
                for (key, value) in entries {
                    dict.insert(*key, value.clone());
                }
            }
        })
    }

    /// Clear one `/TrapNet` annotation's `/LastModified`, `/Version`,
    /// `/AnnotStates` and `/FontFauxing` entries.
    ///
    /// The target must be a `/TrapNet` annotation; unrelated keys such as
    /// `/Rect` or `/Contents` are preserved.
    pub fn clear_page_annotation_trapnet(
        &mut self,
        index: usize,
        annotation_index: usize,
    ) -> Result<()> {
        self.set_page_annotation_trapnet(index, annotation_index, None)
    }
}
