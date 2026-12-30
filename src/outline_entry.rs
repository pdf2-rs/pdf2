//! Outline entry shapes shared by the outline builder: the existing
//! [`ActionOutlineEntry`] and the parallel [`ActionStepOutlineEntry`] carrying
//! `/Next` action chains.

use alloc::string::String;
use alloc::vec::Vec;

use crate::action_next::ActionStep;
use crate::edit::MutableDocument;
use crate::error::Result;
use crate::object::Object;
use crate::outline_author::{ActionOutlineEntry, Builder, OutlineDestination, write_outline_tree};

/// The entry view the outline builder needs, implemented for both public
/// outline entry types.
pub(crate) trait OutlineEntryLike {
    fn title(&self) -> &str;
    fn destination(&self) -> Option<&OutlineDestination>;
    fn has_action(&self) -> bool;
    fn action(&self, builder: &Builder<'_>) -> Result<Option<Object>>;
    fn open(&self) -> bool;
    fn bold(&self) -> bool;
    fn italic(&self) -> bool;
    fn colour(&self) -> Option<[f64; 3]> {
        None
    }
    fn flags(&self) -> i64 {
        (i64::from(self.bold()) << 1) | i64::from(self.italic())
    }
    fn children(&self) -> &[Self]
    where
        Self: Sized;
}

impl OutlineEntryLike for ActionOutlineEntry {
    fn title(&self) -> &str {
        &self.title
    }
    fn destination(&self) -> Option<&OutlineDestination> {
        self.destination.as_ref()
    }
    fn has_action(&self) -> bool {
        self.action.is_some()
    }
    fn action(&self, builder: &Builder<'_>) -> Result<Option<Object>> {
        self.action
            .as_ref()
            .map(|action| builder.action_object(action))
            .transpose()
    }
    fn open(&self) -> bool {
        self.open
    }
    fn bold(&self) -> bool {
        self.bold
    }
    fn italic(&self) -> bool {
        self.italic
    }
    fn children(&self) -> &[Self] {
        &self.children
    }
}

/// One bookmark written by [`MutableDocument::set_outlines_with_action_steps`]
/// (§12.3.3, §12.6.2): an [`ActionOutlineEntry`] whose action carries a
/// `/Next` chain.
///
/// An entry may carry either a destination or an [`ActionStep`], not both.
#[derive(Debug, Clone, PartialEq)]
pub struct ActionStepOutlineEntry {
    /// The `/Title` string.
    pub title: String,
    /// Where the bookmark goes; `None` writes no destination.
    pub destination: Option<OutlineDestination>,
    /// A `/A` action and its `/Next` chain instead of a destination.
    pub action: Option<ActionStep>,
    /// Whether the bookmark starts open (positive `/Count`; meaningful with children).
    pub open: bool,
    /// Whether the title is bold (`/F` bit 2, Table 154).
    pub bold: bool,
    /// Whether the title is italic (`/F` bit 1, Table 154).
    pub italic: bool,
    /// Child bookmarks, in document order.
    pub children: Vec<ActionStepOutlineEntry>,
}

impl OutlineEntryLike for ActionStepOutlineEntry {
    fn title(&self) -> &str {
        &self.title
    }
    fn destination(&self) -> Option<&OutlineDestination> {
        self.destination.as_ref()
    }
    fn has_action(&self) -> bool {
        self.action.is_some()
    }
    fn action(&self, builder: &Builder<'_>) -> Result<Option<Object>> {
        self.action
            .as_ref()
            .map(|action| builder.action_step_object(action))
            .transpose()
    }
    fn open(&self) -> bool {
        self.open
    }
    fn bold(&self) -> bool {
        self.bold
    }
    fn italic(&self) -> bool {
        self.italic
    }
    fn children(&self) -> &[Self] {
        &self.children
    }
}

/// One bookmark written by [`MutableDocument::set_outlines_styled`]
/// (§12.3.3, §12.6.2): an [`ActionStepOutlineEntry`] that may also carry a
/// `/C` title colour.
///
/// An entry may carry either a destination or an [`ActionStep`], not both.
#[derive(Debug, Clone, PartialEq)]
pub struct StyledOutlineEntry {
    /// The `/Title` string.
    pub title: String,
    /// Where the bookmark goes; `None` writes no destination.
    pub destination: Option<OutlineDestination>,
    /// A `/A` action and its `/Next` chain instead of a destination.
    pub action: Option<ActionStep>,
    /// Whether the bookmark starts open (positive `/Count`; meaningful with children).
    pub open: bool,
    /// Whether the title is bold (`/F` bit 2, Table 154).
    pub bold: bool,
    /// Whether the title is italic (`/F` bit 1, Table 154).
    pub italic: bool,
    /// The `/C` title colour as RGB components in `0..=1`; `None` omits it.
    pub colour: Option<[f64; 3]>,
    /// Child bookmarks, in document order.
    pub children: Vec<StyledOutlineEntry>,
}

impl OutlineEntryLike for StyledOutlineEntry {
    fn title(&self) -> &str {
        &self.title
    }
    fn destination(&self) -> Option<&OutlineDestination> {
        self.destination.as_ref()
    }
    fn has_action(&self) -> bool {
        self.action.is_some()
    }
    fn action(&self, builder: &Builder<'_>) -> Result<Option<Object>> {
        self.action
            .as_ref()
            .map(|action| builder.action_step_object(action))
            .transpose()
    }
    fn open(&self) -> bool {
        self.open
    }
    fn bold(&self) -> bool {
        self.bold
    }
    fn italic(&self) -> bool {
        self.italic
    }
    fn colour(&self) -> Option<[f64; 3]> {
        self.colour
    }
    fn children(&self) -> &[Self] {
        &self.children
    }
}

impl MutableDocument {
    /// Replace the catalog's `/Outlines` tree, allowing `/A` actions with
    /// `/Next` chains on items (§12.3.3, §12.6.2).
    ///
    /// Like [`MutableDocument::set_outlines_with_actions`], but each entry's
    /// action is an [`ActionStep`] whose `/Next` follow-ups are written as one
    /// dictionary for a single action or an array for several. An entry that
    /// gives both a destination and an action is refused, as are an invalid
    /// action, an action page past the last page, an undeclared
    /// optional-content group, a chain deeper than the reader accepts, a
    /// chain past the entry cap and every constraint of
    /// [`MutableDocument::set_outlines`]. An empty slice removes `/Outlines`.
    pub fn set_outlines_with_action_steps(
        &mut self,
        entries: &[ActionStepOutlineEntry],
    ) -> Result<()> {
        write_outline_tree(self, entries)
    }

    /// Replace the catalog's `/Outlines` tree, allowing `/C` title colours
    /// on items (§12.3.3 Table 154).
    ///
    /// Like [`MutableDocument::set_outlines_with_action_steps`], but each
    /// entry may also give a `colour`: three
    /// RGB components, each finite and in `0..=1`, written as `/C`; `None`
    /// omits `/C`. Every entry and colour is validated before the overlay
    /// changes. An empty slice removes `/Outlines`.
    pub fn set_outlines_styled(&mut self, entries: &[StyledOutlineEntry]) -> Result<()> {
        write_outline_tree(self, entries)
    }
}
