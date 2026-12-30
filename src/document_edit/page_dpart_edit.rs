//! Page `/DPart` document-part linkage authoring (§7.7.3.3 Table 31,
//! §14.12.3).

use crate::edit::MutableDocument;
use crate::error::Result;
use crate::object::{Object, ObjectId};
use crate::page_dpart::validate_page_dpart_target;

impl MutableDocument {
    /// Set or clear page `index`'s `/DPart` document-part reference
    /// (§7.7.3.3 Table 31, §14.12.3).
    ///
    /// `Some(part)` writes an indirect reference to the `/Type /DPart`
    /// dictionary `part`, which must resolve to a dictionary carrying
    /// `/Type /DPart`. `None` removes `/DPart`. Unrelated page entries are
    /// preserved; a malformed or unresolved reference, a target without
    /// `/Type /DPart`, a direct page, or an out-of-range index is refused
    /// before the page changes.
    pub fn set_page_dpart(&mut self, index: usize, part: Option<ObjectId>) -> Result<()> {
        if let Some(part_id) = part {
            validate_page_dpart_target(self, part_id)?;
        }
        let (page_id, mut page) = self.editable_page(index)?;
        match part {
            Some(part_id) => {
                page.insert("DPart", Object::Reference(part_id));
            }
            None => {
                if page.remove(b"DPart").is_none() {
                    return Ok(());
                }
            }
        }
        self.set_object(page_id, Object::Dictionary(page));
        Ok(())
    }

    /// Remove page `index`'s `/DPart` document-part reference, if present.
    ///
    /// Unrelated page entries are preserved; a page without `/DPart` leaves
    /// the overlay unchanged.
    pub fn clear_page_dpart(&mut self, index: usize) -> Result<()> {
        self.set_page_dpart(index, None)
    }
}
