//! Single-pass page link details: each link's action step and its local or
//! remote destination view, read from one walk of the page's `/Annots`
//! dictionaries (§12.4, §12.6.2, §12.3.2.2).

use alloc::vec::Vec;

use crate::action_detail::ActionBudget;
use crate::action_next::LinkActionStep;
use crate::destination_detail::{DestinationDetail, RemoteDestinationDetail};
use crate::document::Document;
use crate::error::Result;
use crate::page::Page;

/// One link annotation's action step together with its destination details,
/// read from a single `/Annots` pass.
///
/// The action step matches [`Document::link_actions_with_next_on`], `local`
/// matches [`Document::link_destinations_detail_on`] and `remote` matches
/// [`Document::link_remote_destinations_detail_on`] for the same link, so a
/// `/GoTo` or `/Dest` link carries `local` and a `/GoToR` link carries
/// `remote`.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkDetailView {
    /// The link annotation, its complete action and its `/Next` chain.
    pub link: LinkActionStep,
    /// The local destination detail when the link's action is `/GoTo` or it
    /// carries an older `/Dest` destination; `None` for other links.
    pub local: Option<DestinationDetail>,
    /// The remote `/GoToR` destination detail when the link's action is
    /// `/GoToR`; `None` for other links.
    pub remote: Option<RemoteDestinationDetail>,
}

impl Document {
    /// One page's link annotations with their action steps and destination
    /// views, in `/Annots` order.
    ///
    /// Reads every `/Annots` entry once and reports what
    /// [`Document::link_actions_with_next_on`],
    /// [`Document::link_destinations_detail_on`] and
    /// [`Document::link_remote_destinations_detail_on`] report for the link.
    /// Errors keep that order too: a link or action error is returned first,
    /// then a local destination error, then a remote destination error.
    pub fn link_details_with_views_on(&self, page: &Page) -> Result<Vec<LinkDetailView>> {
        let entries = self.annotation_entries(page)?;
        let mut budget = ActionBudget::new();
        let mut views = Vec::with_capacity(entries.len());
        let mut local_error = None;
        let mut remote_error = None;
        for entry in &entries {
            let Some((id, rect, dict)) = self.link_dictionary_of(entry)? else {
                continue;
            };
            let link = self.link_action_step_of(&dict, id, rect, &mut budget)?;
            let mut local = None;
            if local_error.is_none() {
                match self.link_annotation_destination(&dict) {
                    Ok(detail) => local = detail,
                    Err(error) => local_error = Some(error),
                }
            }
            let mut remote = None;
            if local_error.is_none() && remote_error.is_none() {
                match self.link_annotation_remote_destination(&dict) {
                    Ok(detail) => remote = detail,
                    Err(error) => remote_error = Some(error),
                }
            }
            views.push(LinkDetailView {
                link,
                local,
                remote,
            });
        }
        if let Some(error) = local_error.or(remote_error) {
            return Err(error);
        }
        Ok(views)
    }
}
