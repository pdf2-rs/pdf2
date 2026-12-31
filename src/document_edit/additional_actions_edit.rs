//! Catalog and page `/AA` additional-actions authoring (§12.6.3).

use alloc::vec::Vec;

use crate::action::Action;
use crate::action_detail::ActionDetail;
use crate::action_detail_write::{action_detail_object, action_step_object};
use crate::action_next::ActionStep;
use crate::action_write::{PageTarget, action_object};
use crate::additional_actions::{
    AnnotationAdditionalActions, AnnotationPageEventActions, CatalogAdditionalActions,
    MAX_ACTIONS_ENTRIES, PageAdditionalActions,
};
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

/// Serialize a complete-model action chain for an overlay, resolving pages and
/// checking declared optional-content groups before anything changes.
pub(super) fn action_step_object_for_edit(
    edit: &MutableDocument,
    step: &ActionStep,
) -> Result<Object> {
    let groups = declared_oc_groups(edit)?;
    action_step_object(
        step,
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

pub(super) fn detail_entries_dictionary(
    edit: &MutableDocument,
    entries: &[(&str, Option<&ActionDetail>)],
) -> Result<Option<Dictionary>> {
    let mut dict = Dictionary::new();
    for (key, action) in entries {
        if let Some(action) = action {
            dict.insert(
                key.as_bytes().to_vec(),
                action_detail_object_for_edit(edit, action)?,
            );
        }
    }
    if dict.entries().is_empty() {
        Ok(None)
    } else {
        Ok(Some(dict))
    }
}

fn annotation_target(
    edit: &MutableDocument,
    index: usize,
    annotation_index: usize,
) -> Result<(Dictionary, bool)> {
    let page = edit.page(index)?;
    let page_id = page
        .id
        .ok_or_else(|| Error::malformed("a direct page has no object to edit"))?;
    let page_dict = edit
        .get_object(page_id)?
        .as_dict()
        .cloned()
        .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
    let items = edit.page_annotations(&page_dict)?;
    let Some(entry) = items.get(annotation_index) else {
        return Err(Error::malformed(
            "annotation index is past the last annotation",
        ));
    };
    let object = match entry {
        Object::Reference(id) => edit.get_object(*id)?,
        other => other.clone(),
    };
    let dict = object
        .as_dict()
        .cloned()
        .ok_or_else(|| Error::malformed("annotation is not a dictionary"))?;
    let subtype = match dict.get(b"Subtype") {
        Some(value) => match super::shallow(edit, Some(value))? {
            Some(Object::Name(name)) => name,
            _ => return Err(Error::malformed("annotation has no /Subtype name")),
        },
        None => return Err(Error::malformed("annotation has no /Subtype name")),
    };
    Ok((dict, subtype.as_slice() == b"Widget"))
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

    /// Write one annotation's `/AA` pointer and focus triggers
    /// (§12.5.3 Table 166, §12.6.3).
    ///
    /// `/E`, `/X`, `/D`, `/U`, `/Fo` and `/Bl` are written from the modeled
    /// triggers; a trigger that is `None` is omitted. Other `/AA` triggers
    /// (`/PO`, `/PC`, `/PV`, `/PI` and unknown keys) and the annotation's
    /// unrelated keys are preserved; when no `/AA` entries remain, `/AA` is
    /// removed. The target must be an annotation dictionary with a `/Subtype`
    /// name; `/Fo` and `/Bl` are refused for non-widget annotations. Actions
    /// are serialized and validated through [`ActionDetail`], so unsupported,
    /// malformed or oversized actions and invalid destinations are refused
    /// before anything changes.
    pub fn set_page_annotation_additional_actions(
        &mut self,
        index: usize,
        annotation_index: usize,
        actions: &AnnotationAdditionalActions,
    ) -> Result<()> {
        let (dict, is_widget) = annotation_target(self, index, annotation_index)?;
        if !is_widget && (actions.focus.is_some() || actions.blur.is_some()) {
            return Err(Error::malformed(
                "annotation /Fo and /Bl triggers apply only to widget annotations",
            ));
        }
        let entries = [
            ("E", actions.enter.as_ref()),
            ("X", actions.exit.as_ref()),
            ("D", actions.mouse_down.as_ref()),
            ("U", actions.mouse_up.as_ref()),
            ("Fo", actions.focus.as_ref()),
            ("Bl", actions.blur.as_ref()),
        ];
        let new = detail_entries_dictionary(self, &entries)?;
        let mut merged = match dict.get(b"AA") {
            Some(value) => match super::shallow(self, Some(value))? {
                Some(Object::Dictionary(existing)) => existing,
                Some(Object::Null) | None => Dictionary::new(),
                _ => return Err(Error::malformed("/AA must be a dictionary")),
            },
            None => Dictionary::new(),
        };
        for key in [b"E".as_slice(), b"X", b"D", b"U", b"Fo", b"Bl"] {
            merged.remove(key);
        }
        if let Some(new) = new {
            for (key, value) in new.entries() {
                merged.insert(key.clone(), value.clone());
            }
        }
        if merged.len() > MAX_ACTIONS_ENTRIES {
            return Err(Error::TooMany {
                what: "an annotation /AA dictionary's entries",
                limit: MAX_ACTIONS_ENTRIES,
            });
        }
        self.update_annotation(index, annotation_index, |target| {
            if merged.is_empty() {
                target.remove(b"AA");
            } else {
                target.insert("AA", Object::Dictionary(merged));
            }
        })
    }

    /// Remove one annotation's `/AA` additional-actions dictionary.
    pub fn clear_page_annotation_additional_actions(
        &mut self,
        index: usize,
        annotation_index: usize,
    ) -> Result<()> {
        self.set_page_annotation_additional_actions(
            index,
            annotation_index,
            &AnnotationAdditionalActions::default(),
        )
    }

    /// Write one annotation's `/AA` page-event triggers (§12.6.3 Table 197).
    ///
    /// `/PO`, `/PC`, `/PV` and `/PI` are written from the modeled triggers; a
    /// trigger that is `None` is omitted. Other `/AA` triggers (`/E`, `/X`,
    /// `/D`, `/U`, `/Fo`, `/Bl` and unknown keys) and the annotation's
    /// unrelated keys are preserved; when no `/AA` entries remain, `/AA` is
    /// removed. Actions are serialized and validated through [`ActionDetail`],
    /// so unsupported, malformed or oversized actions and invalid destinations
    /// are refused before anything changes.
    pub fn set_page_annotation_page_event_actions(
        &mut self,
        index: usize,
        annotation_index: usize,
        actions: &AnnotationPageEventActions,
    ) -> Result<()> {
        let (dict, _) = annotation_target(self, index, annotation_index)?;
        let entries = [
            ("PO", actions.page_open.as_ref()),
            ("PC", actions.page_close.as_ref()),
            ("PV", actions.page_visible.as_ref()),
            ("PI", actions.page_invisible.as_ref()),
        ];
        let new = detail_entries_dictionary(self, &entries)?;
        let mut merged = match dict.get(b"AA") {
            Some(value) => match super::shallow(self, Some(value))? {
                Some(Object::Dictionary(existing)) => existing,
                Some(Object::Null) | None => Dictionary::new(),
                _ => return Err(Error::malformed("/AA must be a dictionary")),
            },
            None => Dictionary::new(),
        };
        for key in [b"PO".as_slice(), b"PC", b"PV", b"PI"] {
            merged.remove(key);
        }
        if let Some(new) = new {
            for (key, value) in new.entries() {
                merged.insert(key.clone(), value.clone());
            }
        }
        if merged.len() > MAX_ACTIONS_ENTRIES {
            return Err(Error::TooMany {
                what: "an annotation /AA dictionary's entries",
                limit: MAX_ACTIONS_ENTRIES,
            });
        }
        self.update_annotation(index, annotation_index, |target| {
            if merged.is_empty() {
                target.remove(b"AA");
            } else {
                target.insert("AA", Object::Dictionary(merged));
            }
        })
    }

    /// Remove one annotation's `/AA` page-event triggers, preserving its other
    /// `/AA` triggers and unrelated annotation keys.
    pub fn clear_page_annotation_page_event_actions(
        &mut self,
        index: usize,
        annotation_index: usize,
    ) -> Result<()> {
        self.set_page_annotation_page_event_actions(
            index,
            annotation_index,
            &AnnotationPageEventActions::default(),
        )
    }
}

fn validate_dp_reference(edit: &MutableDocument, id: ObjectId) -> Result<()> {
    let object = match edit.get_object(id) {
        Ok(object) => object,
        Err(_) => {
            return Err(Error::malformed(
                "a /GoToDp action's /Dp reference does not resolve",
            ));
        }
    };
    let Object::Dictionary(dict) = object else {
        return Err(Error::malformed(
            "a /GoToDp action's /Dp must reference a dictionary",
        ));
    };
    crate::action_embedded::validate_dpart_type(edit, &dict)
}

fn validate_extended_step(
    edit: &MutableDocument,
    step: &crate::action_extended::ExtendedActionStep,
    depth: usize,
    entries: &mut usize,
) -> Result<()> {
    if depth > crate::action_next::ACTION_NEXT_MAX_DEPTH {
        return Err(Error::malformed(
            "an action /Next chain is nested too deeply",
        ));
    }
    *entries += 1;
    if *entries > crate::action_next::ACTION_NEXT_MAX_ENTRIES {
        return Err(Error::TooMany {
            what: "action /Next chain entries",
            limit: crate::action_next::ACTION_NEXT_MAX_ENTRIES,
        });
    }
    if let crate::action_extended::ExtendedAction::GoToDp(action) = &step.action
        && let crate::action_embedded::GoToDpTarget::Reference(id) = action.target
    {
        validate_dp_reference(edit, id)?;
    }
    for child in &step.next {
        validate_extended_step(edit, child, depth + 1, entries)?;
    }
    Ok(())
}

/// Serialize an extended action step for an overlay, resolving pages,
/// checking declared optional-content groups and validating `/GoToDp`
/// references before anything changes.
pub(super) fn action_extended_step_object_for_edit(
    edit: &MutableDocument,
    step: &crate::action_extended::ExtendedActionStep,
) -> Result<Object> {
    let mut entries = 0;
    validate_extended_step(edit, step, 1, &mut entries)?;
    let groups = declared_oc_groups(edit)?;
    crate::action_extended_write::action_extended_step_object(
        step,
        |index| page_target(edit, index),
        |id| groups.iter().any(|group| group.number == id.number),
    )
}
