//! Additional-actions dictionaries `/AA` (§12.6.3).

use crate::action::Action;
use crate::action_detail::ActionDetail;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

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

/// Catalog `/AA` additional actions with every structured action kind
/// (§12.6.3).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CatalogAdditionalActionsDetail {
    /// `/WC`: before closing the document.
    pub will_close: Option<ActionDetail>,
    /// `/WS`: before saving the document.
    pub will_save: Option<ActionDetail>,
    /// `/DS`: after saving the document.
    pub did_save: Option<ActionDetail>,
    /// `/WP`: before printing the document.
    pub will_print: Option<ActionDetail>,
    /// `/DP`: after printing the document.
    pub did_print: Option<ActionDetail>,
}

/// Page `/AA` additional actions with every structured action kind
/// (§12.6.3).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageAdditionalActionsDetail {
    /// `/O`: when the page is opened.
    pub open: Option<ActionDetail>,
    /// `/C`: when the page is closed.
    pub close: Option<ActionDetail>,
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
        None | Some(ActionDetail::Action(Action::Other("none"))) => Ok(None),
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

    /// Read the catalog's `/AA` triggers with every structured action kind.
    pub fn catalog_additional_actions_detail(
        &self,
    ) -> Result<Option<CatalogAdditionalActionsDetail>> {
        let catalog = self.catalog_dict()?;
        let Some(dict) = aa_dictionary(self, &catalog, "/AA entries")? else {
            return Ok(None);
        };
        Ok(Some(CatalogAdditionalActionsDetail {
            will_close: trigger_detail(self, &dict, b"WC")?,
            will_save: trigger_detail(self, &dict, b"WS")?,
            did_save: trigger_detail(self, &dict, b"DS")?,
            will_print: trigger_detail(self, &dict, b"WP")?,
            did_print: trigger_detail(self, &dict, b"DP")?,
        }))
    }

    /// Read page `index`'s `/AA` triggers with every structured action kind.
    pub fn page_additional_actions_detail(
        &self,
        index: usize,
    ) -> Result<Option<PageAdditionalActionsDetail>> {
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
        Ok(Some(PageAdditionalActionsDetail {
            open: trigger_detail(self, &aa, b"O")?,
            close: trigger_detail(self, &aa, b"C")?,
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
}
