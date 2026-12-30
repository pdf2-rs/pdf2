//! Popup annotation initially-open state (`/Open`, §12.5.6.15 Table 188).

use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;

impl Document {
    /// The `/Open` initially-open state of the page's annotations, in
    /// `/Annots` order.
    ///
    /// Only a `/Subtype /Popup` annotation contributes a value: `Some(true)`
    /// or `Some(false)` when `/Open` is present and boolean, and `None` when
    /// `/Open` is absent or null (the default is `false`). Non-popup
    /// annotations contribute `None`, and a non-boolean `/Open` on a popup is
    /// refused as malformed.
    pub fn page_popup_open_states(&self, index: usize) -> Result<Vec<Option<bool>>> {
        let entries = self.annotation_dicts(index)?;
        let mut out = Vec::with_capacity(entries.len());
        for (_, dict) in &entries {
            let is_popup = matches!(
                self.resolve_shallow(dict.get(b"Subtype"))?,
                Some(Object::Name(name)) if name.as_slice() == b"Popup"
            );
            if !is_popup {
                out.push(None);
                continue;
            }
            let open = match dict.get(b"Open") {
                None => None,
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::Boolean(open)) => Some(open),
                    Some(Object::Null) | None => None,
                    _ => {
                        return Err(Error::malformed(
                            "a Popup annotation /Open must be a boolean",
                        ));
                    }
                },
            };
            out.push(open);
        }
        Ok(out)
    }
}
