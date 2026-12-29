//! Page `/VP` viewport array authoring (§12.9.1, Table 265).

use crate::edit::MutableDocument;
use crate::error::Result;
use crate::object::Object;
use crate::page_viewport::{Viewport, array};

impl MutableDocument {
    /// Replace page `index`'s `/VP` viewport array (Table 265).
    ///
    /// Each [`Viewport`] becomes a `/Type /Viewport` dictionary with its
    /// required `/BBox`, optional `/Name` text string, `/Measure` built
    /// through the rectilinear or geospatial writer, and optional opaque
    /// `/PtData` dictionary preserved verbatim. All viewports are validated
    /// before the page changes; non-finite bounds, both measure kinds at once,
    /// more than 4096 viewports, over-long names and malformed measure values
    /// are refused. Unrelated page entries are preserved. An empty slice
    /// removes `/VP`, the same as
    /// [`clear_page_viewports`](Self::clear_page_viewports).
    pub fn set_page_viewports(&mut self, index: usize, viewports: &[Viewport]) -> Result<()> {
        let items = array(viewports)?;
        if items.is_empty() {
            return self.clear_page_viewports(index);
        }
        let (page_id, mut page) = self.editable_page(index)?;
        page.insert("VP", Object::Array(items));
        self.set_object(page_id, Object::Dictionary(page));
        Ok(())
    }

    /// Remove page `index`'s `/VP` viewport array, if present.
    ///
    /// Unrelated page entries are preserved; a no-op when the page has no
    /// `/VP` leaves the overlay unchanged.
    pub fn clear_page_viewports(&mut self, index: usize) -> Result<()> {
        let (page_id, mut page) = self.editable_page(index)?;
        if page.remove(b"VP").is_some() {
            self.set_object(page_id, Object::Dictionary(page));
        }
        Ok(())
    }
}
