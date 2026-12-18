//! Page-level write helpers for the editing overlay.

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::Object;

impl MutableDocument {
    /// Set or clear a page's `/Tabs` order (`R`, `C`, `S` or `A`).
    pub fn set_page_tab_order(&mut self, index: usize, order: Option<&str>) -> Result<()> {
        if let Some(value) = order
            && !matches!(value, "R" | "C" | "S" | "A")
        {
            return Err(Error::malformed("unknown page tab order"));
        }
        let page = self.page(index)?;
        let id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to edit"))?;
        let mut dict = self
            .get_object(id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        match order {
            Some(value) => {
                dict.insert("Tabs", Object::name(value));
            }
            None => {
                dict.remove(b"Tabs");
            }
        }
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }

    /// Set or clear a page's `/Dur` automatic-advance duration in seconds.
    pub fn set_page_duration(&mut self, index: usize, seconds: Option<f64>) -> Result<()> {
        if let Some(value) = seconds
            && (!value.is_finite() || value < 0.0)
        {
            return Err(Error::malformed("page /Dur must be non-negative"));
        }
        let page = self.page(index)?;
        let id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to edit"))?;
        let mut dict = self
            .get_object(id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        match seconds {
            Some(value) => {
                dict.insert("Dur", Object::Real(value));
            }
            None => {
                dict.remove(b"Dur");
            }
        }
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }
}
