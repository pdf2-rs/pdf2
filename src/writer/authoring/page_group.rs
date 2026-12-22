//! Page `/Group` transparency group authoring on [`DocumentBuilder`] (§11.4).

use crate::error::Result;
use crate::page_group::PageGroup;

impl super::DocumentBuilder {
    /// Set page `index`'s `/Group` transparency group attributes (§11.4).
    pub fn set_page_group(&mut self, index: usize, group: &PageGroup) -> Result<()> {
        let dict = crate::page_group::dictionary(group)?;
        self.page_dictionary_mut(index)?
            .insert("Group", crate::object::Object::Dictionary(dict));
        Ok(())
    }

    /// Remove page `index`'s `/Group` dictionary, if present.
    pub fn clear_page_group(&mut self, index: usize) -> Result<()> {
        self.page_dictionary_mut(index)?.remove(b"Group");
        Ok(())
    }
}
