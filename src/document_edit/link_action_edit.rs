//! Structured `/A` action authoring on `/Link` annotations (§12.4, §12.6).

use alloc::vec::Vec;

use super::additional_actions_edit::{
    action_detail_object_for_edit, action_extended_step_object_for_edit,
    action_step_object_for_edit,
};
use super::annotation_edit::validated_link_rect;
use crate::action_detail::ActionDetail;
use crate::action_extended::ExtendedActionStep;
use crate::action_next::ActionStep;
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Rect;

/// Most annotation entries one page may hold, matching the reader.
const MAX_PAGE_ANNOTATIONS: usize = 4096;

pub(super) fn link_annotation_index(
    edit: &MutableDocument,
    index: usize,
    annotation_index: usize,
) -> Result<(ObjectId, Dictionary, Vec<Object>)> {
    let (page_id, page_dict) = edit.editable_page(index)?;
    let items = edit.page_annotations(&page_dict)?;
    if annotation_index >= items.len() {
        return Err(Error::malformed(
            "annotation index is past the last annotation",
        ));
    }
    let subtype = match &items[annotation_index] {
        Object::Reference(id) => {
            let object = edit.get_object(*id)?;
            object
                .as_dict()
                .and_then(|dict| dict.get(b"Subtype").cloned())
        }
        Object::Dictionary(dict) => dict.get(b"Subtype").cloned(),
        _ => None,
    };
    let subtype = match subtype {
        Some(Object::Name(name)) => name,
        Some(value) if matches!(value, Object::Reference(_)) => {
            match edit.resolve(Some(&value))? {
                Some(Object::Name(name)) => name,
                _ => Vec::new(),
            }
        }
        _ => Vec::new(),
    };
    if subtype.as_slice() != b"Link" {
        return Err(Error::malformed("the annotation is not a /Link annotation"));
    }
    Ok((page_id, page_dict, items))
}

impl MutableDocument {
    /// Add a `/Link` annotation carrying a structured [`ActionDetail`] (§12.6).
    ///
    /// The action is serialized and validated before the page changes, so an
    /// `Action::Other`, an out-of-range destination page, a reserved form
    /// flag bit or an undeclared optional content group leaves the overlay
    /// unchanged. Every action is accepted, including the base actions and
    /// `/SubmitForm`, `/ResetForm`, `/ImportData` and `/SetOCGState`.
    pub fn add_link_annotation_with_action(
        &mut self,
        index: usize,
        rect: Rect,
        action: &ActionDetail,
    ) -> Result<ObjectId> {
        let action = action_detail_object_for_edit(self, action)?;
        self.add_link_with_action_object(index, rect, action)
    }

    /// Add a `/Link` annotation carrying an [`ActionStep`] and its `/Next`
    /// chain (§12.6.2).
    ///
    /// The chain is serialized and validated before the page changes, so an
    /// unsupported action, out-of-range destination page, reserved form flag
    /// bit, undeclared optional-content group, chain deeper than the reader
    /// accepts or chain past the entry cap leaves the overlay unchanged. A
    /// single `/Next` action is written as a dictionary and several as an
    /// array.
    pub fn add_link_annotation_with_next(
        &mut self,
        index: usize,
        rect: Rect,
        action: &ActionStep,
    ) -> Result<ObjectId> {
        let action = action_step_object_for_edit(self, action)?;
        self.add_link_with_action_object(index, rect, action)
    }

    fn add_link_with_action_object(
        &mut self,
        index: usize,
        rect: Rect,
        action: Object,
    ) -> Result<ObjectId> {
        let rect = validated_link_rect(rect)?;
        let (page_id, mut page_dict) = self.editable_page(index)?;
        let mut items = self.page_annotations(&page_dict)?;
        if items.len() >= MAX_PAGE_ANNOTATIONS {
            return Err(Error::TooMany {
                what: "page annotation entries",
                limit: MAX_PAGE_ANNOTATIONS,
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
        annot.insert("A", action);
        let annot_id = self.try_add_object(Object::Dictionary(annot))?;
        items.push(Object::Reference(annot_id));
        page_dict.insert("Annots", Object::Array(items));
        self.set_object(page_id, Object::Dictionary(page_dict));
        Ok(annot_id)
    }

    /// Add a `/Link` annotation carrying an [`ExtendedActionStep`] and its
    /// `/Next` chain (§12.6, §12.6.4.4, §12.6.4.5).
    ///
    /// Like [`MutableDocument::add_link_annotation_with_next`], but the action
    /// may also be `/GoToE` or `/GoToDp`. The action and chain are serialized
    /// and validated before the page changes, including resolving `/GoToDp`
    /// references and refusing malformed targets or chains.
    pub fn add_link_annotation_extended(
        &mut self,
        index: usize,
        rect: Rect,
        action: &ExtendedActionStep,
    ) -> Result<ObjectId> {
        let action = action_extended_step_object_for_edit(self, action)?;
        self.add_link_with_action_object(index, rect, action)
    }

    /// Replace one `/Link` annotation's `/A` action with an
    /// [`ExtendedActionStep`] and its `/Next` chain (§12.6, §12.6.4.4,
    /// §12.6.4.5).
    ///
    /// The action may be `/GoToE` or `/GoToDp` beside every [`ActionDetail`]
    /// action. Validation happens before the annotation changes, and the
    /// older `/Dest` entry is removed so the new action is the only target.
    pub fn set_link_action_extended(
        &mut self,
        index: usize,
        annotation_index: usize,
        action: &ExtendedActionStep,
    ) -> Result<()> {
        let value = action_extended_step_object_for_edit(self, action)?;
        self.set_link_with_action_object(index, annotation_index, value)
    }

    /// Replace one `/Link` annotation's `/A` action (§12.6).
    ///
    /// The annotation must be a `/Link`; its older `/Dest` entry is removed so
    /// the new action is the only target. Validation happens before the
    /// annotation changes.
    pub fn set_link_action(
        &mut self,
        index: usize,
        annotation_index: usize,
        action: &ActionDetail,
    ) -> Result<()> {
        let value = action_detail_object_for_edit(self, action)?;
        self.set_link_with_action_object(index, annotation_index, value)
    }

    /// Replace one `/Link` annotation's `/A` action with an [`ActionStep`] and
    /// its `/Next` chain (§12.6.2).
    ///
    /// Validation happens before the annotation changes, with the same
    /// refusals as [`MutableDocument::add_link_annotation_with_next`] plus the
    /// requirement that the target is a `/Link`. The older `/Dest` entry is
    /// removed so the new chain is the only target.
    pub fn set_link_action_with_next(
        &mut self,
        index: usize,
        annotation_index: usize,
        action: &ActionStep,
    ) -> Result<()> {
        let value = action_step_object_for_edit(self, action)?;
        self.set_link_with_action_object(index, annotation_index, value)
    }

    fn set_link_with_action_object(
        &mut self,
        index: usize,
        annotation_index: usize,
        value: Object,
    ) -> Result<()> {
        let (page_id, mut page_dict, mut items) =
            link_annotation_index(self, index, annotation_index)?;
        match items[annotation_index].clone() {
            Object::Reference(id) => {
                let mut dict = self
                    .get_object(id)?
                    .as_dict()
                    .cloned()
                    .ok_or_else(|| Error::malformed("annotation is not a dictionary"))?;
                dict.insert("A", value);
                dict.remove(b"Dest");
                self.set_object(id, Object::Dictionary(dict));
            }
            Object::Dictionary(mut dict) => {
                dict.insert("A", value);
                dict.remove(b"Dest");
                items[annotation_index] = Object::Dictionary(dict);
                page_dict.insert("Annots", Object::Array(items));
                self.set_object(page_id, Object::Dictionary(page_dict));
            }
            _ => return Err(Error::malformed("annotation is not a dictionary")),
        }
        Ok(())
    }

    /// Remove one `/Link` annotation's `/A` action and older `/Dest` target.
    ///
    /// The annotation must be a `/Link`; other annotations and an out-of-range
    /// index are refused.
    pub fn clear_link_action(&mut self, index: usize, annotation_index: usize) -> Result<()> {
        let (page_id, mut page_dict, mut items) =
            link_annotation_index(self, index, annotation_index)?;
        match items[annotation_index].clone() {
            Object::Reference(id) => {
                let mut dict = self
                    .get_object(id)?
                    .as_dict()
                    .cloned()
                    .ok_or_else(|| Error::malformed("annotation is not a dictionary"))?;
                if dict.remove(b"A").is_some() || dict.remove(b"Dest").is_some() {
                    self.set_object(id, Object::Dictionary(dict));
                }
            }
            Object::Dictionary(mut dict) => {
                dict.remove(b"A");
                dict.remove(b"Dest");
                items[annotation_index] = Object::Dictionary(dict);
                page_dict.insert("Annots", Object::Array(items));
                self.set_object(page_id, Object::Dictionary(page_dict));
            }
            _ => return Err(Error::malformed("annotation is not a dictionary")),
        }
        Ok(())
    }
}
