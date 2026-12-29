//! Page `/BoxColorInfo` and `/SeparationInfo` authoring on [`DocumentBuilder`]
//! (§14.11.2.2 Table 396, §14.11.4 Table 400).

use alloc::vec::Vec;

use crate::error::Result;
use crate::object::Object;
use crate::page_prepress::{BoxColorInfo, SeparationInfo};

impl super::DocumentBuilder {
    /// Set page `index`'s `/BoxColorInfo` dictionary (Table 396).
    ///
    /// Every box style is validated before the builder changes; see
    /// [`MutableDocument::set_page_box_color_info`] for the refusal rules.
    ///
    /// [`MutableDocument::set_page_box_color_info`]: crate::MutableDocument::set_page_box_color_info
    pub fn set_page_box_color_info(&mut self, index: usize, info: &BoxColorInfo) -> Result<()> {
        let dict = crate::page_prepress::box_color_dictionary(info)?;
        let page = self.page_dictionary_mut(index)?;
        page.insert("BoxColorInfo", Object::Dictionary(dict));
        Ok(())
    }

    /// Remove page `index`'s `/BoxColorInfo` dictionary, if present.
    pub fn clear_page_box_color_info(&mut self, index: usize) -> Result<()> {
        self.page_dictionary_mut(index)?.remove(b"BoxColorInfo");
        Ok(())
    }

    /// Set page `index`'s `/SeparationInfo` dictionary (Table 400).
    ///
    /// Every `/Pages` reference, the device colorant and any colour space are
    /// validated before the builder changes.
    pub fn set_page_separation_info(&mut self, index: usize, info: &SeparationInfo) -> Result<()> {
        let page_ids: Vec<Option<crate::object::ObjectId>> =
            self.page_object_ids()?.into_iter().map(Some).collect();
        let dict = crate::page_prepress::separation_dictionary(info, &page_ids)?;
        let page = self.page_dictionary_mut(index)?;
        page.insert("SeparationInfo", Object::Dictionary(dict));
        Ok(())
    }

    /// Remove page `index`'s `/SeparationInfo` dictionary, if present.
    pub fn clear_page_separation_info(&mut self, index: usize) -> Result<()> {
        self.page_dictionary_mut(index)?.remove(b"SeparationInfo");
        Ok(())
    }
}
