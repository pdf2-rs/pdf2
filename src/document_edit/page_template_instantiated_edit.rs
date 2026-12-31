//! Page `/TemplateInstantiated` authoring (§7.7.3.3 Table 30).

use crate::edit::MutableDocument;
use crate::error::Result;
use crate::object::Object;

impl MutableDocument {
    /// Set or clear a page's `/TemplateInstantiated` flag (§7.7.3.3 Table 30).
    ///
    /// `None` removes `/TemplateInstantiated`; the value is a strict boolean.
    /// Validation happens before the page changes.
    pub fn set_page_template_instantiated(
        &mut self,
        index: usize,
        value: Option<bool>,
    ) -> Result<()> {
        let (page_id, mut page) = self.editable_page(index)?;
        match value {
            Some(flag) => {
                page.insert("TemplateInstantiated", Object::Boolean(flag));
                self.set_object(page_id, Object::Dictionary(page));
            }
            None => {
                if page.remove(b"TemplateInstantiated").is_some() {
                    self.set_object(page_id, Object::Dictionary(page));
                }
            }
        }
        Ok(())
    }
}
