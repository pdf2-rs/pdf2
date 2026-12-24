//! Catalog and page `/AA` additional-actions authoring (§12.6.3).

use alloc::vec::Vec;

use crate::action::Action;
use crate::action_detail::ActionDetail;
use crate::action_detail_write::action_detail_object;
use crate::action_write::{PageTarget, action_object};
use crate::additional_actions::{CatalogAdditionalActions, PageAdditionalActions};
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

fn catalog_id(edit: &MutableDocument) -> Result<ObjectId> {
    match edit.base().trailer().get(b"Root") {
        Some(Object::Reference(id)) => Ok(*id),
        _ => Err(Error::malformed("/Root must be an indirect object")),
    }
}

pub(super) fn page_target(edit: &MutableDocument, index: usize) -> Result<PageTarget> {
    let page = edit.page(index)?;
    let id = page
        .id
        .ok_or_else(|| Error::malformed("a direct page cannot be an action target"))?;
    Ok(PageTarget {
        id,
        media_box: page.media_box,
    })
}

/// The optional-content group ids an overlay declares, including groups the
/// same edit added.
pub(crate) fn declared_oc_groups(edit: &MutableDocument) -> Result<Vec<ObjectId>> {
    match super::oc_properties::load(edit)? {
        Some(state) => super::oc_properties::group_ids(edit, &state.properties),
        None => Ok(Vec::new()),
    }
}

/// Serialize a complete-model action for an overlay, resolving pages and
/// checking declared optional-content groups before anything changes.
pub(super) fn action_detail_object_for_edit(
    edit: &MutableDocument,
    action: &ActionDetail,
) -> Result<Object> {
    let groups = declared_oc_groups(edit)?;
    action_detail_object(
        action,
        |index| page_target(edit, index),
        |id| groups.iter().any(|group| group.number == id.number),
    )
}

pub(super) fn entries_dictionary(
    edit: &MutableDocument,
    entries: &[(&str, Option<&Action>)],
) -> Result<Option<Dictionary>> {
    let mut dict = Dictionary::new();
    for (key, action) in entries {
        if let Some(action) = action {
            dict.insert(
                key.as_bytes().to_vec(),
                action_object(action, |index| page_target(edit, index))?,
            );
        }
    }
    if dict.entries().is_empty() {
        Ok(None)
    } else {
        Ok(Some(dict))
    }
}

impl MutableDocument {
    /// Replace the catalog's `/AA` additional-actions dictionary (§12.6.3).
    ///
    /// `/WC`, `/WS`, `/DS`, `/WP` and `/DP` are written from the modeled
    /// triggers; a trigger that is `None` is omitted and an all-`None` struct
    /// removes `/AA`. Modeled actions (`GoTo`, `URI`, `GoToR`, `Launch`,
    /// `Thread`, `Hide` and `Named`) are serialized and validated before the
    /// catalog changes; `Action::Other` and an invalid destination are refused.
    pub fn set_catalog_additional_actions(
        &mut self,
        actions: &CatalogAdditionalActions,
    ) -> Result<()> {
        let entries = [
            ("WC", actions.will_close.as_ref()),
            ("WS", actions.will_save.as_ref()),
            ("DS", actions.did_save.as_ref()),
            ("WP", actions.will_print.as_ref()),
            ("DP", actions.did_print.as_ref()),
        ];
        let aa = entries_dictionary(self, &entries)?;
        let root_id = catalog_id(self)?;
        let mut catalog = self
            .get_object(root_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
        match aa {
            Some(dict) => {
                catalog.insert("AA", Object::Dictionary(dict));
            }
            None => {
                catalog.remove(b"AA");
            }
        }
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Remove the catalog's `/AA` additional-actions dictionary.
    pub fn clear_catalog_additional_actions(&mut self) -> Result<()> {
        self.set_catalog_additional_actions(&CatalogAdditionalActions::default())
    }

    /// Write page `index`'s `/AA` additional-actions dictionary (§12.6.3).
    ///
    /// `/O` (open) and `/C` (close) are written from the modeled triggers; an
    /// all-`None` struct removes `/AA`. Invalid actions are refused before the
    /// page changes.
    pub fn set_page_additional_actions(
        &mut self,
        index: usize,
        actions: &PageAdditionalActions,
    ) -> Result<()> {
        let page = self.page(index)?;
        let page_id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to edit"))?;
        let mut page_dict = self
            .get_object(page_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        let entries = [("O", actions.open.as_ref()), ("C", actions.close.as_ref())];
        let aa = entries_dictionary(self, &entries)?;
        match aa {
            Some(dict) => {
                page_dict.insert("AA", Object::Dictionary(dict));
            }
            None => {
                page_dict.remove(b"AA");
            }
        }
        self.set_object(page_id, Object::Dictionary(page_dict));
        Ok(())
    }

    /// Remove page `index`'s `/AA` additional-actions dictionary.
    pub fn clear_page_additional_actions(&mut self, index: usize) -> Result<()> {
        self.set_page_additional_actions(index, &PageAdditionalActions::default())
    }
}
