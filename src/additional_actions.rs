//! Additional-actions dictionaries `/AA` (§12.6.3).

use crate::action::Action;
use crate::action_detail::{ActionBudget, ActionDetail};
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use alloc::vec::Vec;

pub(crate) const MAX_ACTIONS_ENTRIES: usize = 4096;

/// Catalog `/AA` additional actions (§12.6.3).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CatalogAdditionalActions {
    /// `/WC`: before closing the document.
    pub will_close: Option<Action>,
    /// `/WS`: before saving the document.
    pub will_save: Option<Action>,
    /// `/DS`: after saving the document.
    pub did_save: Option<Action>,
    /// `/WP`: before printing the document.
    pub will_print: Option<Action>,
    /// `/DP`: after printing the document.
    pub did_print: Option<Action>,
}

/// Page `/AA` additional actions (§12.6.3).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageAdditionalActions {
    /// `/O`: when the page is opened.
    pub open: Option<Action>,
    /// `/C`: when the page is closed.
    pub close: Option<Action>,
}

/// Annotation `/AA` additional actions (§12.5.3 Table 166, §12.6.3).
///
/// The `/Fo` and `/Bl` triggers apply to widget annotations only; the other
/// triggers apply to every annotation subtype.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AnnotationAdditionalActions {
    /// `/E`: when the cursor enters the annotation's active area.
    pub enter: Option<ActionDetail>,
    /// `/X`: when the cursor exits the annotation's active area.
    pub exit: Option<ActionDetail>,
    /// `/D`: when the mouse button is pressed inside the active area.
    pub mouse_down: Option<ActionDetail>,
    /// `/U`: when the mouse button is released inside the active area.
    pub mouse_up: Option<ActionDetail>,
    /// `/Fo`: when the annotation receives the input focus (widgets only).
    pub focus: Option<ActionDetail>,
    /// `/Bl`: when the annotation loses the input focus (widgets only).
    pub blur: Option<ActionDetail>,
}

/// Annotation `/AA` page-event additional actions (§12.6.3 Table 197).
///
/// `/PO`, `/PC`, `/PV` and `/PI` fire when the page containing the annotation
/// is opened, closed, becomes visible or becomes invisible. They apply to
/// every annotation subtype and are kept separate from the pointer and focus
/// triggers in [`AnnotationAdditionalActions`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AnnotationPageEventActions {
    /// `/PO`: when the page containing the annotation is opened.
    pub page_open: Option<ActionDetail>,
    /// `/PC`: when the page containing the annotation is closed.
    pub page_close: Option<ActionDetail>,
    /// `/PV`: when the page containing the annotation becomes visible.
    pub page_visible: Option<ActionDetail>,
    /// `/PI`: when the page containing the annotation becomes invisible.
    pub page_invisible: Option<ActionDetail>,
}

fn aa_dictionary(
    document: &Document,
    value: Option<Object>,
    what: &'static str,
) -> Result<Option<Dictionary>> {
    let Some(value) = value else {
        return Ok(None);
    };
    let value = match value {
        Object::Reference(id) => document.get_object(id)?,
        other => other,
    };
    match value {
        Object::Dictionary(dict) => {
            if dict.entries().len() > MAX_ACTIONS_ENTRIES {
                return Err(Error::TooMany {
                    what,
                    limit: MAX_ACTIONS_ENTRIES,
                });
            }
            Ok(Some(dict))
        }
        Object::Null => Ok(None),
        _ => Err(Error::malformed("/AA must be a dictionary")),
    }
}

pub(crate) fn trigger(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
) -> Result<Option<Action>> {
    let mut budget = ActionBudget::new();
    trigger_budget(document, dict, key, &mut budget)
}

pub(crate) fn trigger_budget(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    budget: &mut ActionBudget,
) -> Result<Option<Action>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    let resolved = match document.resolve_shallow(Some(value))? {
        Some(Object::Null) | None => return Ok(None),
        Some(Object::Dictionary(dict)) => Object::Dictionary(dict),
        _ => {
            return Err(Error::malformed(
                "an /AA entry must be an action dictionary",
            ));
        }
    };
    match document.action_detail_budget(Some(&resolved), budget)? {
        Action::Other("none") => Ok(None),
        action => Ok(Some(action)),
    }
}

fn trigger_detail_budget(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
    budget: &mut ActionBudget,
) -> Result<Option<ActionDetail>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    let resolved = match document.resolve_shallow(Some(value))? {
        Some(Object::Null) | None => return Ok(None),
        Some(Object::Dictionary(dict)) => Object::Dictionary(dict),
        _ => {
            return Err(Error::malformed(
                "an /AA entry must be an action dictionary",
            ));
        }
    };
    match document.action_detail_entry_budget(Some(&resolved), budget)? {
        Some(ActionDetail::Action(Action::Other("none"))) | None => Ok(None),
        action => Ok(action),
    }
}

impl Document {
    /// Read the catalog's `/AA` additional-actions dictionary (§12.6.3).
    ///
    /// Returns `None` when absent; a non-dictionary `/AA`, a non-dictionary
    /// trigger value or more than 4096 entries is refused.
    pub fn catalog_additional_actions(&self) -> Result<Option<CatalogAdditionalActions>> {
        let root = match self.trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => {
                return Err(Error::Malformed {
                    what: "trailer /Root must be an indirect reference",
                    offset: None,
                });
            }
        };
        let aa = self.with_object(root, |object| {
            let Object::Dictionary(catalog) = object else {
                return Err(Error::Malformed {
                    what: "catalog /Root is not a dictionary",
                    offset: None,
                });
            };
            Ok(catalog.get(b"AA").cloned())
        })?;
        let Some(dict) = aa_dictionary(self, aa, "/AA entries")? else {
            return Ok(None);
        };
        let mut budget = ActionBudget::new();
        Ok(Some(CatalogAdditionalActions {
            will_close: trigger_budget(self, &dict, b"WC", &mut budget)?,
            will_save: trigger_budget(self, &dict, b"WS", &mut budget)?,
            did_save: trigger_budget(self, &dict, b"DS", &mut budget)?,
            will_print: trigger_budget(self, &dict, b"WP", &mut budget)?,
            did_print: trigger_budget(self, &dict, b"DP", &mut budget)?,
        }))
    }

    /// Read page `index`'s `/AA` additional-actions dictionary (§12.6.3).
    pub fn page_additional_actions(&self, index: usize) -> Result<Option<PageAdditionalActions>> {
        let Some(id) = self.page_object_id(index)? else {
            return Ok(None);
        };
        let aa = self.with_object(id, |object| {
            let Some(dict) = object.as_dict() else {
                return Err(Error::malformed("the page object is not a dictionary"));
            };
            Ok(dict.get(b"AA").cloned())
        })?;
        let Some(aa) = aa_dictionary(self, aa, "/AA entries")? else {
            return Ok(None);
        };
        let mut budget = ActionBudget::new();
        Ok(Some(PageAdditionalActions {
            open: trigger_budget(self, &aa, b"O", &mut budget)?,
            close: trigger_budget(self, &aa, b"C", &mut budget)?,
        }))
    }

    /// The `/AA` additional actions of page `index`'s annotations, in
    /// `/Annots` order (§12.5.3 Table 166, §12.6.3).
    ///
    /// Each entry is `None` when the annotation has no `/AA` dictionary.
    /// A non-widget annotation carrying a `/Fo` or `/Bl` trigger is refused as
    /// malformed (Table 166 limits those triggers to widgets), matching the
    /// writer. A non-dictionary `/AA`, a non-dictionary trigger value, more
    /// than 4096 `/AA` entries and action-model errors are refused like the
    /// catalog and page readers. Retained action fields share the
    /// [`ACTION_AGGREGATE_MAX_ENTRIES`](crate::ACTION_AGGREGATE_MAX_ENTRIES)
    /// budget across every annotation and trigger on the page.
    pub fn page_annotation_additional_actions(
        &self,
        index: usize,
    ) -> Result<Vec<Option<AnnotationAdditionalActions>>> {
        let entries = self.annotation_dicts(index)?;
        let mut out = Vec::with_capacity(entries.len());
        let mut budget = ActionBudget::new();
        for (_, dict) in entries {
            let Some(aa) = aa_dictionary(
                self,
                dict.get(b"AA").cloned(),
                "an annotation /AA dictionary's entries",
            )?
            else {
                out.push(None);
                continue;
            };
            let actions = AnnotationAdditionalActions {
                enter: trigger_detail_budget(self, &aa, b"E", &mut budget)?,
                exit: trigger_detail_budget(self, &aa, b"X", &mut budget)?,
                mouse_down: trigger_detail_budget(self, &aa, b"D", &mut budget)?,
                mouse_up: trigger_detail_budget(self, &aa, b"U", &mut budget)?,
                focus: trigger_detail_budget(self, &aa, b"Fo", &mut budget)?,
                blur: trigger_detail_budget(self, &aa, b"Bl", &mut budget)?,
            };
            if dict.subtype() != "Widget" && (actions.focus.is_some() || actions.blur.is_some()) {
                return Err(Error::malformed(
                    "annotation /Fo and /Bl triggers apply only to widget annotations",
                ));
            }
            out.push(Some(actions));
        }
        Ok(out)
    }

    /// The `/AA` page-event additional actions of page `index`'s annotations,
    /// in `/Annots` order (§12.6.3 Table 197).
    ///
    /// Each entry is `None` when the annotation has no `/AA` dictionary; an
    /// `/AA` holding only pointer or focus triggers yields an all-`None`
    /// [`AnnotationPageEventActions`]. A non-dictionary `/AA`, a
    /// non-dictionary trigger value, more than 4096 `/AA` entries and
    /// action-model errors are refused like the catalog and page readers.
    /// Retained action fields share the
    /// [`ACTION_AGGREGATE_MAX_ENTRIES`](crate::ACTION_AGGREGATE_MAX_ENTRIES)
    /// budget across every annotation and trigger on the page.
    pub fn page_annotation_page_event_actions(
        &self,
        index: usize,
    ) -> Result<Vec<Option<AnnotationPageEventActions>>> {
        let entries = self.annotation_dicts(index)?;
        let mut out = Vec::with_capacity(entries.len());
        let mut budget = ActionBudget::new();
        for (_, dict) in entries {
            let Some(aa) = aa_dictionary(
                self,
                dict.get(b"AA").cloned(),
                "an annotation /AA dictionary's entries",
            )?
            else {
                out.push(None);
                continue;
            };
            out.push(Some(AnnotationPageEventActions {
                page_open: trigger_detail_budget(self, &aa, b"PO", &mut budget)?,
                page_close: trigger_detail_budget(self, &aa, b"PC", &mut budget)?,
                page_visible: trigger_detail_budget(self, &aa, b"PV", &mut budget)?,
                page_invisible: trigger_detail_budget(self, &aa, b"PI", &mut budget)?,
            }));
        }
        Ok(out)
    }
}
