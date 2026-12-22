//! Page transition effect authoring on [`DocumentBuilder`] (§12.4.4, Table 164).

use crate::error::{Error, Result};
use crate::object::Object;

impl super::DocumentBuilder {
    /// Set or clear `/Dm`, `/M` and `/Di` on an existing page `/Trans`
    /// dictionary (§12.4.4, Table 164).
    ///
    /// The style and duration are preserved; a page with no `/Trans`, an
    /// invalid effect value or an out-of-range page is refused without
    /// changing the builder.
    pub fn set_page_transition_effect(
        &mut self,
        index: usize,
        dimension: Option<&str>,
        motion: Option<&str>,
        direction: Option<i64>,
    ) -> Result<()> {
        crate::document_edit::transition_edit::check_effect(dimension, motion, direction)?;
        let page = self.page_dictionary_mut(index)?;
        let mut transition = match page.get(b"Trans") {
            Some(Object::Dictionary(dict)) => dict.clone(),
            _ => return Err(Error::malformed("the page has no /Trans transition")),
        };
        crate::document_edit::transition_edit::write_effect(
            &mut transition,
            dimension,
            motion,
            direction,
        );
        if transition.entries().is_empty() {
            page.remove(b"Trans");
        } else {
            page.insert("Trans", Object::Dictionary(transition));
        }
        Ok(())
    }
}
