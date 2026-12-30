//! Page `/StructParents` authoring (§7.7.3.4 Table 30).

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::Object;

impl MutableDocument {
    /// Set or clear page `index`'s `/StructParents` integer (§7.7.3.4).
    ///
    /// `Some(value)` writes the non-negative integer `value`; `None` removes
    /// the entry. A negative value is refused before the page changes, and a
    /// direct or out-of-range page is refused like other page edit helpers.
    pub fn set_page_struct_parents(&mut self, index: usize, value: Option<i64>) -> Result<()> {
        if let Some(number) = value
            && number < 0
        {
            return Err(Error::malformed(
                "page /StructParents must be a non-negative integer",
            ));
        }
        let (page_id, mut page) = self.editable_page(index)?;
        match value {
            Some(number) => {
                page.insert("StructParents", Object::Integer(number));
            }
            None => {
                if page.remove(b"StructParents").is_none() {
                    return Ok(());
                }
            }
        }
        self.set_object(page_id, Object::Dictionary(page));
        Ok(())
    }
}
