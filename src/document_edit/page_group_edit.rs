//! Page `/Group` transparency group authoring (§11.4).

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::Object;

impl MutableDocument {
    /// Set page `index`'s `/Group` transparency group attributes (§11.4).
    ///
    /// The page dictionary must be indirect; an out-of-range page, direct
    /// page or invalid colour-space name is refused before the overlay
    /// changes. Unrelated page entries are preserved.
    pub fn set_page_group(
        &mut self,
        index: usize,
        group: &crate::page_group::PageGroup,
    ) -> Result<()> {
        let dict = crate::page_group::dictionary(group)?;
        let page = self.page(index)?;
        let id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to edit"))?;
        let mut page_dict = self
            .get_object(id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        page_dict.insert("Group", Object::Dictionary(dict));
        self.set_object(id, Object::Dictionary(page_dict));
        Ok(())
    }

    /// Remove page `index`'s `/Group` dictionary, if present.
    pub fn clear_page_group(&mut self, index: usize) -> Result<()> {
        let page = self.page(index)?;
        let id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to edit"))?;
        let Some(mut dict) = self.get_object(id)?.as_dict().cloned() else {
            return Err(Error::malformed("the page object is not a dictionary"));
        };
        if dict.remove(b"Group").is_some() {
            self.set_object(id, Object::Dictionary(dict));
        }
        Ok(())
    }
}
