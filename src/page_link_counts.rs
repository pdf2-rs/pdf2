//! Per-page link action counts.

use alloc::vec::Vec;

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

    /// Number of link annotations whose action is not URI or GoTo.
    pub fn page_link_other_count(&self, index: usize) -> Result<usize> {
        let page = self.page(index)?;
        Ok(self
            .links_on(&page)?
            .iter()
            .filter(|link| !matches!(link.action, LinkAction::Uri(_) | LinkAction::GoTo(_)))
            .count())
    }

    /// Target page indexes (or `None`) for the page's /GoTo links.
    pub fn page_link_goto_targets(&self, index: usize) -> Result<Vec<Option<usize>>> {
        let page = self.page(index)?;
        Ok(self
            .links_on(&page)?
            .into_iter()
            .filter_map(|link| match link.action {
                LinkAction::GoTo(destination) => Some(destination.page),
                _ => None,
            })
            .collect())
    }
}
