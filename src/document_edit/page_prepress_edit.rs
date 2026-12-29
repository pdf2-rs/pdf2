//! Page prepress entries `/BoxColorInfo` and `/SeparationInfo` authoring
//! (§14.11.2.2 Table 396, §14.11.4 Table 400).

use crate::edit::MutableDocument;
use crate::error::Result;
use crate::object::Object;
use crate::page_prepress::page_ids_without_direct;
use crate::page_prepress::{BoxColorInfo, SeparationInfo};

impl MutableDocument {
    /// Set page `index`'s `/BoxColorInfo` dictionary (Table 396).
    ///
    /// Every box style is validated before the page changes: colours must
    /// have three finite components in `0.0..=1.0`, widths must be finite and
    /// non-negative, style names non-empty and dash arrays finite and
    /// non-negative. Unrelated page entries are preserved.
    pub fn set_page_box_color_info(&mut self, index: usize, info: &BoxColorInfo) -> Result<()> {
        let dict = crate::page_prepress::box_color_dictionary(info)?;
        let (page_id, mut page) = self.editable_page(index)?;
        page.insert("BoxColorInfo", Object::Dictionary(dict));
        self.set_object(page_id, Object::Dictionary(page));
        Ok(())
    }

    /// Remove page `index`'s `/BoxColorInfo` dictionary, if present.
    pub fn clear_page_box_color_info(&mut self, index: usize) -> Result<()> {
        let (page_id, mut page) = self.editable_page(index)?;
        if page.remove(b"BoxColorInfo").is_some() {
            self.set_object(page_id, Object::Dictionary(page));
        }
        Ok(())
    }

    /// Set page `index`'s `/SeparationInfo` dictionary (Table 400).
    ///
    /// `/Pages` indices must reference existing indirect pages, the
    /// `/DeviceColorant` must be non-empty and at most 4096 bytes, and an
    /// optional `/ColorSpace` must be a valid Separation or DeviceN array.
    /// All validation runs before the page changes; unrelated page entries
    /// are preserved.
    pub fn set_page_separation_info(&mut self, index: usize, info: &SeparationInfo) -> Result<()> {
        let page_ids = page_ids_without_direct(self)?;
        let dict = crate::page_prepress::separation_dictionary(info, &page_ids)?;
        let (page_id, mut page) = self.editable_page(index)?;
        page.insert("SeparationInfo", Object::Dictionary(dict));
        self.set_object(page_id, Object::Dictionary(page));
        Ok(())
    }

    /// Remove page `index`'s `/SeparationInfo` dictionary, if present.
    pub fn clear_page_separation_info(&mut self, index: usize) -> Result<()> {
        let (page_id, mut page) = self.editable_page(index)?;
        if page.remove(b"SeparationInfo").is_some() {
            self.set_object(page_id, Object::Dictionary(page));
        }
        Ok(())
    }
}
