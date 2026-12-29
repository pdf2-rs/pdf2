//! Page `/VP` viewport array authoring on [`DocumentBuilder`] (§12.9.1,
//! Table 265).

use crate::error::Result;
use crate::page_viewport::Viewport;

impl super::DocumentBuilder {
    /// Replace page `index`'s `/VP` viewport array (Table 265).
    ///
    /// Every viewport is validated before the builder changes; an empty slice
    /// removes `/VP`. See [`MutableDocument::set_page_viewports`] for the
    /// validation rules.
    ///
    /// [`MutableDocument::set_page_viewports`]: crate::MutableDocument::set_page_viewports
    pub fn set_page_viewports(&mut self, index: usize, viewports: &[Viewport]) -> Result<()> {
        let items = crate::page_viewport::array(viewports)?;
        let page = self.page_dictionary_mut(index)?;
        if items.is_empty() {
            page.remove(b"VP");
        } else {
            page.insert("VP", crate::object::Object::Array(items));
        }
        Ok(())
    }

    /// Remove page `index`'s `/VP` viewport array, if present.
    pub fn clear_page_viewports(&mut self, index: usize) -> Result<()> {
        self.page_dictionary_mut(index)?.remove(b"VP");
        Ok(())
    }
}
