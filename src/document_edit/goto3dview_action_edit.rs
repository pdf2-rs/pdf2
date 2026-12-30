//! `/GoTo3DView` action authoring on `/Link` annotations (§12.6.4.16).

use alloc::vec::Vec;

use crate::action_3d_view::{GoTo3DView, GoTo3DViewTarget};
use crate::document::ObjectSource;
use crate::document_edit::link_action_edit::link_annotation_index;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, PdfString};

const VIEW_KEYWORDS: [&[u8]; 5] = [b"F", b"L", b"N", b"P", b"D"];

impl MutableDocument {
    /// Set or clear one `/Link` annotation's `/GoTo3DView` action
    /// (§12.6.4.16).
    ///
    /// The annotation must be a `/Link`. With `Some(action)`, `/TA` in the
    /// action must reference an existing `/3D` annotation and the action is
    /// written to `/A`, removing any older `/Dest` entry; an existing `/A`
    /// is replaced and unrelated annotation keys are preserved. With `None`,
    /// the annotation's `/A` and `/Dest` entries are removed. Validation
    /// happens before the annotation changes, so a bad target, negative view
    /// index, empty view name, unknown view keyword or non-`/Link` annotation
    /// leaves the overlay unchanged.
    pub fn set_page_annotation_goto3dview_action(
        &mut self,
        index: usize,
        annotation_index: usize,
        action: Option<&GoTo3DView>,
    ) -> Result<()> {
        let value = match action {
            Some(action) => Some(self.goto3dview_action_object(action)?),
            None => None,
        };
        let (page_id, mut page_dict, mut items) =
            link_annotation_index(self, index, annotation_index)?;
        match items[annotation_index].clone() {
            Object::Reference(id) => {
                let mut dict = self
                    .get_object(id)?
                    .as_dict()
                    .cloned()
                    .ok_or_else(|| Error::malformed("annotation is not a dictionary"))?;
                apply_action(&mut dict, value);
                self.set_object(id, Object::Dictionary(dict));
            }
            Object::Dictionary(mut dict) => {
                apply_action(&mut dict, value);
                items[annotation_index] = Object::Dictionary(dict);
                page_dict.insert("Annots", Object::Array(items));
                self.set_object(page_id, Object::Dictionary(page_dict));
            }
            _ => return Err(Error::malformed("annotation is not a dictionary")),
        }
        Ok(())
    }

    fn goto3dview_action_object(&self, action: &GoTo3DView) -> Result<Object> {
        let target = self.get_object(action.annotation)?;
        let target = target.as_dict().ok_or_else(|| {
            Error::malformed("a /GoTo3DView action's /TA does not resolve to a dictionary")
        })?;
        let subtype = match target.get(b"Subtype") {
            Some(value) => self.resolve_shallow(Some(value))?.unwrap_or(Object::Null),
            None => Object::Null,
        };
        if subtype.as_name() != Some(b"3D".as_slice()) {
            return Err(Error::malformed(
                "a /GoTo3DView action's /TA must be a /3D annotation",
            ));
        }
        let mut dict = Dictionary::new();
        dict.insert("S", Object::name("GoTo3DView"));
        dict.insert("TA", Object::Reference(action.annotation));
        if let Some(view) = &action.view {
            dict.insert("V", goto3dview_view_object(view)?);
        }
        Ok(Object::Dictionary(dict))
    }
}

fn apply_action(dict: &mut Dictionary, value: Option<Object>) {
    match value {
        Some(value) => {
            dict.insert("A", value);
            dict.remove(b"Dest");
        }
        None => {
            dict.remove(b"A");
            dict.remove(b"Dest");
        }
    }
}

fn goto3dview_view_object(view: &GoTo3DViewTarget) -> Result<Object> {
    match view {
        GoTo3DViewTarget::Index(index) => {
            if *index < 0 {
                return Err(Error::malformed(
                    "a /GoTo3DView action's /V index is negative",
                ));
            }
            Ok(Object::Integer(*index))
        }
        GoTo3DViewTarget::Name(name) => {
            if name.is_empty() {
                return Err(Error::malformed("a /GoTo3DView action's /V name is empty"));
            }
            if let Some(keyword) = VIEW_KEYWORDS
                .iter()
                .find(|keyword| **keyword == name.as_bytes())
            {
                return Ok(Object::Name(keyword.to_vec()));
            }
            crate::caps::check_text(name)?;
            let mut string = PdfString::literal(Vec::new());
            string.set_text_value(name);
            Ok(Object::String(string))
        }
    }
}
