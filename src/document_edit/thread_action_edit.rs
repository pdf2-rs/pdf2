//! `/Thread` action authoring, including the `/B` bead selector
//! (§12.6.4.7 Table 209).

use alloc::vec::Vec;

use crate::action_thread::{
    ThreadActionDetail, ThreadBeadSelector, bead_object, destination_object, page_ids_from_pages,
    read_thread_fields,
};
use crate::document::ObjectSource;
use crate::document_edit::link_action_edit::link_annotation_index;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, PdfString};

fn file_object(file: &str) -> Result<Object> {
    if file.is_empty() {
        return Err(Error::malformed("a /Thread action file is empty"));
    }
    crate::caps::check_text(file)?;
    let mut string = PdfString::literal(Vec::new());
    string.set_text_value(file);
    Ok(Object::String(string))
}

/// An existing `/A` action dictionary and its object id when indirect.
struct ExistingAction {
    action_id: Option<ObjectId>,
    dict: Dictionary,
}

/// Resolve an annotation's `/A` entry and return the annotation dictionary,
/// the annotation's object id (when indirect), and the resolved action
/// dictionary (when present and a dictionary).
fn annotation_action(
    edit: &MutableDocument,
    index: usize,
    annotation_index: usize,
) -> Result<(Dictionary, Option<ObjectId>, Option<ExistingAction>)> {
    let (_, _, items) = link_annotation_index(edit, index, annotation_index)?;
    let (annot_id, annot) = match items[annotation_index].clone() {
        Object::Reference(id) => {
            let object = edit.get_object(id)?;
            let dict = object
                .as_dict()
                .cloned()
                .ok_or_else(|| Error::malformed("annotation is not a dictionary"))?;
            (Some(id), dict)
        }
        Object::Dictionary(dict) => (None, dict),
        _ => return Err(Error::malformed("annotation is not a dictionary")),
    };
    let action = match annot.get(b"A") {
        Some(Object::Reference(id)) => match edit.get_object(*id)? {
            Object::Dictionary(dict) => Some(ExistingAction {
                action_id: Some(*id),
                dict,
            }),
            Object::Null => None,
            _ => {
                return Err(Error::malformed("the annotation /A must be a dictionary"));
            }
        },
        Some(Object::Dictionary(dict)) => Some(ExistingAction {
            action_id: None,
            dict: dict.clone(),
        }),
        Some(Object::Null) | None => None,
        Some(_) => {
            return Err(Error::malformed("the annotation /A must be a dictionary"));
        }
    };
    Ok((annot, annot_id, action))
}

fn write_action(
    edit: &mut MutableDocument,
    index: usize,
    annotation_index: usize,
    annot_id: Option<ObjectId>,
    annot: Dictionary,
    indirect_action: Option<ObjectId>,
    action: Dictionary,
) -> Result<()> {
    if let Some(action_id) = indirect_action {
        edit.set_object(action_id, Object::Dictionary(action));
        return Ok(());
    }
    let mut annot = annot;
    annot.insert("A", Object::Dictionary(action));
    match annot_id {
        Some(id) => edit.set_object(id, Object::Dictionary(annot)),
        None => {
            let (page_id, mut page_dict) = edit.editable_page(index)?;
            let mut items = edit.page_annotations(&page_dict)?;
            items[annotation_index] = Object::Dictionary(annot);
            page_dict.insert("Annots", Object::Array(items));
            edit.set_object(page_id, Object::Dictionary(page_dict));
        }
    }
    Ok(())
}

fn ensure_thread_action(
    edit: &MutableDocument,
    action: Option<&ExistingAction>,
    page_ids: &alloc::collections::BTreeSet<u32>,
) -> Result<Dictionary> {
    let Some(action) = action else {
        return Err(Error::malformed(
            "the annotation /A is not a /Thread action",
        ));
    };
    let kind = edit.resolve_shallow(action.dict.get(b"S"))?;
    if kind.as_ref().and_then(Object::as_name) != Some(b"Thread".as_slice()) {
        return Err(Error::malformed(
            "the annotation /A is not a /Thread action",
        ));
    }
    read_thread_fields(edit, &action.dict, page_ids)?;
    Ok(action.dict.clone())
}

impl MutableDocument {
    /// Set or clear one `/Link` annotation's `/B` bead selector on its
    /// `/Thread` action (§12.6.4.7 Table 209).
    ///
    /// The annotation must be a `/Link` whose `/A` is a valid `/Thread`
    /// action. `Some` validates the selector before anything changes: an
    /// index must be non-negative, and a reference must resolve to a bead
    /// dictionary with a `/P` page reference and a finite `/R` rectangle.
    /// Only `/B` is written or removed; `/S`, `/D`, `/F` and every unrelated
    /// action or annotation key are preserved. `None` removes `/B` when
    /// present and leaves the rest of the action intact.
    pub fn set_page_annotation_thread_bead(
        &mut self,
        index: usize,
        annotation_index: usize,
        bead: Option<&ThreadBeadSelector>,
    ) -> Result<()> {
        let page_ids = page_ids_from_pages(&self.pages()?);
        let (annot, annot_id, action) = annotation_action(self, index, annotation_index)?;
        let mut dict = ensure_thread_action(self, action.as_ref(), &page_ids)?;
        match bead {
            Some(bead) => {
                let value = bead_object(self, bead, &page_ids)?;
                dict.insert("B", value);
            }
            None => {
                dict.remove(b"B");
            }
        }
        let indirect = action.as_ref().and_then(|action| action.action_id);
        write_action(
            self,
            index,
            annotation_index,
            annot_id,
            annot,
            indirect,
            dict,
        )
    }

    /// Set or clear one `/Link` annotation's `/A` action as a `/Thread`
    /// action with its optional `/B` bead selector (§12.6.4.7 Table 209).
    ///
    /// `Some` validates `/F`, `/D` and `/B` before anything changes: `/D`
    /// must be a valid thread dictionary (or indirect reference to one), or a
    /// non-negative index; `/B` follows the same rules as
    /// [`MutableDocument::set_page_annotation_thread_bead`]. Setting writes
    /// `/S /Thread`, `/D`, `/F` when named and `/B` when named into the
    /// existing `/A` dictionary, preserving unrelated action and annotation
    /// keys; an absent `/F` or `/B` removes that entry. `None` removes `/A`
    /// only when it is a `/Thread` action, refusing any other action so it is
    /// not silently discarded.
    pub fn set_page_annotation_thread_action(
        &mut self,
        index: usize,
        annotation_index: usize,
        action: Option<&ThreadActionDetail>,
    ) -> Result<()> {
        let page_ids = page_ids_from_pages(&self.pages()?);
        let (mut annot, annot_id, existing) = annotation_action(self, index, annotation_index)?;
        match action {
            Some(action) => {
                let destination = destination_object(self, &action.destination, &page_ids)?;
                let bead = match &action.bead {
                    Some(bead) => Some(bead_object(self, bead, &page_ids)?),
                    None => None,
                };
                let file = match &action.file {
                    Some(file) => Some(file_object(file)?),
                    None => None,
                };
                let mut dict = existing
                    .as_ref()
                    .map(|action| action.dict.clone())
                    .unwrap_or_else(Dictionary::new);
                dict.insert("S", Object::name("Thread"));
                dict.insert("D", destination);
                match file {
                    Some(file) => {
                        dict.insert("F", file);
                    }
                    None => {
                        dict.remove(b"F");
                    }
                }
                match bead {
                    Some(bead) => {
                        dict.insert("B", bead);
                    }
                    None => {
                        dict.remove(b"B");
                    }
                }
                let indirect = existing.as_ref().and_then(|action| action.action_id);
                write_action(
                    self,
                    index,
                    annotation_index,
                    annot_id,
                    annot,
                    indirect,
                    dict,
                )
            }
            None => {
                if let Some(action) = &existing {
                    let kind = self.resolve_shallow(action.dict.get(b"S"))?;
                    if kind.as_ref().and_then(Object::as_name) != Some(b"Thread".as_slice()) {
                        return Err(Error::malformed(
                            "the annotation /A is not a /Thread action",
                        ));
                    }
                }
                annot.remove(b"A");
                annot.remove(b"Dest");
                match annot_id {
                    Some(id) => self.set_object(id, Object::Dictionary(annot)),
                    None => {
                        let (page_id, mut page_dict) = self.editable_page(index)?;
                        let mut items = self.page_annotations(&page_dict)?;
                        items[annotation_index] = Object::Dictionary(annot);
                        page_dict.insert("Annots", Object::Array(items));
                        self.set_object(page_id, Object::Dictionary(page_dict));
                    }
                }
                Ok(())
            }
        }
    }
}
