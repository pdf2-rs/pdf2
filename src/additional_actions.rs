//! Additional-actions dictionaries `/AA` (§12.6.3).

use crate::action::Action;
use crate::action_detail::ActionDetail;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use alloc::vec::Vec;

const MAX_ACTIONS_ENTRIES: usize = 4096;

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

fn aa_dictionary(
    document: &Document,
    parent: &Dictionary,
    what: &'static str,
) -> Result<Option<Dictionary>> {
    let Some(value) = parent.get(b"AA") else {
        return Ok(None);
    };
    match document.resolve_shallow(Some(value))? {
        Some(Object::Dictionary(dict)) => {
            if dict.entries().len() > MAX_ACTIONS_ENTRIES {
                return Err(Error::TooMany {
                    what,
                    limit: MAX_ACTIONS_ENTRIES,
                });
            }
            Ok(Some(dict))
        }
        Some(Object::Null) | None => Ok(None),
        _ => Err(Error::malformed("/AA must be a dictionary")),
    }
}

pub(crate) fn trigger(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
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
    match document.action_detail(Some(&resolved))? {
        Action::Other("none") => Ok(None),
        action => Ok(Some(action)),
    }
}

pub(crate) fn trigger_detail(
    document: &Document,
    dict: &Dictionary,
    key: &[u8],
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
    match document.action_detail_entry(Some(&resolved))? {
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
        let catalog = self.catalog_dict()?;
        let Some(dict) = aa_dictionary(self, &catalog, "/AA entries")? else {
            return Ok(None);
        };
        Ok(Some(CatalogAdditionalActions {
            will_close: trigger(self, &dict, b"WC")?,
            will_save: trigger(self, &dict, b"WS")?,
            did_save: trigger(self, &dict, b"DS")?,
            will_print: trigger(self, &dict, b"WP")?,
            did_print: trigger(self, &dict, b"DP")?,
        }))
    }

    /// Read page `index`'s `/AA` additional-actions dictionary (§12.6.3).
    pub fn page_additional_actions(&self, index: usize) -> Result<Option<PageAdditionalActions>> {
        let page = self.page(index)?;
        let Some(id) = page.id else {
            return Ok(None);
        };
        let binding = self.get_object(id)?;
        let dict = binding
            .as_dict()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        let Some(aa) = aa_dictionary(self, dict, "/AA entries")? else {
            return Ok(None);
        };
        Ok(Some(PageAdditionalActions {
            open: trigger(self, &aa, b"O")?,
            close: trigger(self, &aa, b"C")?,
        }))
    }

    /// The `/AA` additional actions of page `index`'s annotations, in
    /// `/Annots` order (§12.5.3 Table 166, §12.6.3).
    ///
    /// Each entry is `None` when the annotation has no `/AA` dictionary.
    /// A non-dictionary `/AA`, a non-dictionary trigger value, more than 4096
    /// `/AA` entries and action-model errors are refused like the catalog and
    /// page readers.
    pub fn page_annotation_additional_actions(
        &self,
        index: usize,
    ) -> Result<Vec<Option<AnnotationAdditionalActions>>> {
        let entries = self.annotation_dicts(index)?;
        let mut out = Vec::with_capacity(entries.len());
        for (_, dict) in entries {
            let Some(aa) = aa_dictionary(self, &dict, "an annotation /AA dictionary's entries")?
            else {
                out.push(None);
                continue;
            };
            out.push(Some(AnnotationAdditionalActions {
                enter: trigger_detail(self, &aa, b"E")?,
                exit: trigger_detail(self, &aa, b"X")?,
                mouse_down: trigger_detail(self, &aa, b"D")?,
                mouse_up: trigger_detail(self, &aa, b"U")?,
                focus: trigger_detail(self, &aa, b"Fo")?,
                blur: trigger_detail(self, &aa, b"Bl")?,
            }));
        }
        Ok(out)
    }
}
