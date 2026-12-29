//! Catalog and page `/AA` additional-actions authoring on [`DocumentBuilder`]
//! (§12.6.3).

use alloc::vec::Vec;

use crate::action::Action;
use crate::action_detail::ActionDetail;
use crate::action_detail_write::action_detail_object;
use crate::action_write::{PageTarget, action_object};
use crate::additional_actions::{
    CatalogAdditionalActions, CatalogAdditionalActionsDetail, PageAdditionalActions,
    PageAdditionalActionsDetail,
};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};
use crate::page::Rect;

use super::DocumentBuilder;

pub(super) fn page_target(builder: &DocumentBuilder, index: usize) -> Result<PageTarget> {
    let id = builder
        .page_object_ids()?
        .get(index)
        .copied()
        .ok_or_else(|| Error::malformed("page index is past the last page"))?;
    let media_box = match builder.objects.get(&id.number) {
        Some(Object::Dictionary(dict)) => dict
            .get(b"MediaBox")
            .and_then(Object::as_array)
            .and_then(|items| {
                let values: Option<Vec<f64>> = items.iter().map(Object::as_real).collect();
                values
                    .filter(|values| values.len() == 4)
                    .map(|values| Rect::new(values[0], values[1], values[2], values[3]))
            }),
        _ => return Err(Error::malformed("the page object is not a dictionary")),
    };
    Ok(PageTarget { id, media_box })
}

fn entries_dictionary(
    builder: &DocumentBuilder,
    entries: &[(&str, Option<&Action>)],
) -> Result<Option<Dictionary>> {
    let mut dict = Dictionary::new();
    for (key, action) in entries {
        if let Some(action) = action {
            dict.insert(
                key.as_bytes().to_vec(),
                action_object(action, |index| page_target(builder, index))?,
            );
        }
    }
    if dict.entries().is_empty() {
        Ok(None)
    } else {
        Ok(Some(dict))
    }
}

fn detail_entries_dictionary(
    builder: &DocumentBuilder,
    entries: &[(&str, Option<&ActionDetail>)],
) -> Result<Option<Dictionary>> {
    let mut dict = Dictionary::new();
    for (key, action) in entries {
        if let Some(action) = action {
            dict.insert(
                key.as_bytes().to_vec(),
                action_detail_object(
                    action,
                    |index| page_target(builder, index),
                    |_| false,
                    |_| {
                        Err(Error::malformed(
                            "a /GoToDp action names an undeclared document part",
                        ))
                    },
                )?,
            );
        }
    }
    if dict.entries().is_empty() {
        Ok(None)
    } else {
        Ok(Some(dict))
    }
}

impl DocumentBuilder {
    /// Replace the catalog's `/AA` additional-actions dictionary (§12.6.3).
    ///
    /// Modeled triggers and actions are validated before the catalog changes;
    /// an all-`None` struct removes `/AA` and `Action::Other` is refused.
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
        let catalog = self.catalog_dictionary_mut()?;
        match aa {
            Some(dict) => {
                catalog.insert("AA", Object::Dictionary(dict));
            }
            None => {
                catalog.remove(b"AA");
            }
        }
        Ok(())
    }

    /// Replace the catalog's `/AA` dictionary using the complete action model.
    pub fn set_catalog_additional_actions_detail(
        &mut self,
        actions: &CatalogAdditionalActionsDetail,
    ) -> Result<()> {
        let entries = [
            ("WC", actions.will_close.as_ref()),
            ("WS", actions.will_save.as_ref()),
            ("DS", actions.did_save.as_ref()),
            ("WP", actions.will_print.as_ref()),
            ("DP", actions.did_print.as_ref()),
        ];
        let aa = detail_entries_dictionary(self, &entries)?;
        let catalog = self.catalog_dictionary_mut()?;
        match aa {
            Some(dict) => {
                catalog.insert("AA", Object::Dictionary(dict));
            }
            None => {
                catalog.remove(b"AA");
            }
        }
        Ok(())
    }

    /// Remove the catalog's `/AA` additional-actions dictionary.
    pub fn clear_catalog_additional_actions(&mut self) -> Result<()> {
        self.catalog_dictionary_mut()?.remove(b"AA");
        Ok(())
    }

    /// Remove the catalog's `/AA` additional-actions dictionary.
    pub fn clear_catalog_additional_actions_detail(&mut self) -> Result<()> {
        self.set_catalog_additional_actions_detail(&CatalogAdditionalActionsDetail::default())
    }

    /// Write page `index`'s `/AA` additional-actions dictionary (§12.6.3).
    ///
    /// Reserved triggers are validated before the page changes; an all-`None`
    /// struct removes `/AA`.
    pub fn set_page_additional_actions(
        &mut self,
        index: usize,
        actions: &PageAdditionalActions,
    ) -> Result<()> {
        let _ = page_target(self, index)?;
        let entries = [("O", actions.open.as_ref()), ("C", actions.close.as_ref())];
        let aa = entries_dictionary(self, &entries)?;
        let page = self.page_dictionary_mut(index)?;
        match aa {
            Some(dict) => {
                page.insert("AA", Object::Dictionary(dict));
            }
            None => {
                page.remove(b"AA");
            }
        }
        Ok(())
    }

    /// Write page `index`'s `/AA` dictionary using the complete action model.
    pub fn set_page_additional_actions_detail(
        &mut self,
        index: usize,
        actions: &PageAdditionalActionsDetail,
    ) -> Result<()> {
        let _ = page_target(self, index)?;
        let entries = [("O", actions.open.as_ref()), ("C", actions.close.as_ref())];
        let aa = detail_entries_dictionary(self, &entries)?;
        let page = self.page_dictionary_mut(index)?;
        match aa {
            Some(dict) => {
                page.insert("AA", Object::Dictionary(dict));
            }
            None => {
                page.remove(b"AA");
            }
        }
        Ok(())
    }

    /// Remove page `index`'s `/AA` additional-actions dictionary.
    pub fn clear_page_additional_actions(&mut self, index: usize) -> Result<()> {
        self.page_dictionary_mut(index)?.remove(b"AA");
        Ok(())
    }

    /// Remove page `index`'s `/AA` additional-actions dictionary.
    pub fn clear_page_additional_actions_detail(&mut self, index: usize) -> Result<()> {
        self.set_page_additional_actions_detail(index, &PageAdditionalActionsDetail::default())
    }
}
