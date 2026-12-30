//! Per-page `/OutputIntents` override authoring (§14.11.2 Table 30).

use alloc::vec;

use crate::document_edit::output_intents_edit::output_intent_items;
use crate::edit::MutableDocument;
use crate::error::Result;
use crate::intents::{OutputIntentEntry, validate_output_intents};
use crate::object::Object;

impl MutableDocument {
    /// Replace page `index`'s own `/OutputIntents` array (§14.11.2 Table 30).
    ///
    /// Each [`OutputIntentEntry`] becomes one `/Type /OutputIntent` dictionary
    /// in declaration order; a supplied ICC profile is embedded as an
    /// indirect `/DestOutputProfile` stream with its `/N` component count.
    /// Validation matches [`MutableDocument::set_output_intents`] and runs
    /// before the page changes. An empty slice clears the page override;
    /// unrelated page entries and the catalog's `/OutputIntents` array are
    /// preserved.
    pub fn set_page_output_intents(
        &mut self,
        index: usize,
        intents: &[OutputIntentEntry],
    ) -> Result<()> {
        if intents.is_empty() {
            return self.clear_page_output_intents(index);
        }
        validate_output_intents(intents)?;
        let refs = vec![None; intents.len()];
        self.atomic(|edit| {
            let (page_id, mut page) = edit.editable_page(index)?;
            let items = output_intent_items(edit, intents, &refs)?;
            page.insert("OutputIntents", Object::Array(items));
            edit.set_object(page_id, Object::Dictionary(page));
            Ok(())
        })
    }

    /// Remove page `index`'s own `/OutputIntents` override, if present.
    ///
    /// The catalog's `/OutputIntents` array is left untouched and unrelated
    /// page entries are preserved.
    pub fn clear_page_output_intents(&mut self, index: usize) -> Result<()> {
        let (page_id, mut page) = self.editable_page(index)?;
        if page.remove(b"OutputIntents").is_some() {
            self.set_object(page_id, Object::Dictionary(page));
        }
        Ok(())
    }
}
