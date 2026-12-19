//! Per-page link action counts.

use crate::document::Document;
use crate::error::Result;
use crate::navigate::LinkAction;

impl Document {
    /// Number of URI link annotations on the page.
    pub fn page_link_uri_count(&self, index: usize) -> Result<usize> {
        let page = self.page(index)?;
        Ok(self
            .links_on(&page)?
            .iter()
            .filter(|link| matches!(link.action, LinkAction::Uri(_)))
            .count())
    }

    /// Number of internal GoTo link annotations on the page.
    pub fn page_link_goto_count(&self, index: usize) -> Result<usize> {
        let page = self.page(index)?;
        Ok(self
            .links_on(&page)?
            .iter()
            .filter(|link| matches!(link.action, LinkAction::GoTo(_)))
            .count())
    }
}
