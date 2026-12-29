//! Link actions (§12.6): where a link or `/OpenAction` goes.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use crate::navigate::{Destination, DestinationKind, Link};
use crate::object::ObjectId;
use crate::page::Rect;

/// A destination in another document, from a `/GoToR` action (§12.6.4.2).
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteDestination {
    /// The page number in the remote document (zero-based), when `/D` names one.
    pub page: Option<usize>,
    /// The destination view kind, from an array's second element.
    pub kind: DestinationKind,
    /// The named destination in the remote document, when `/D` is a name or
    /// string.
    pub name: Option<String>,
}

/// Deepest `/GoToE` target dictionary chain accepted, matching the other
/// action and tree depth bounds.
pub(crate) const MAX_GOTOE_TARGET_DEPTH: usize = 64;

/// How a `/GoToE` target dictionary relates the current document to the target
/// (§12.6.4.4, Table 205).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoToERelationship {
    /// `/P`: the target is the parent of the current document.
    Parent,
    /// `/C`: the target is a child of the current document.
    Child,
}

/// The `/P` locator of a `/GoToE` child target: a zero-based page number or a
/// named destination.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GoToETargetPage {
    /// An integer page number (zero-based).
    Page(usize),
    /// A named destination in the current document.
    Named(String),
}

/// The `/A` locator of a `/GoToE` child target: a zero-based annotation index
/// or the annotation's `/NM` name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GoToETargetAnnotation {
    /// An annotation index (zero-based) in the page's `/Annots` array.
    Index(usize),
    /// The annotation's `/NM` name.
    Name(String),
}

/// One target dictionary in a `/GoToE` action's `/T` chain (§12.6.4.4,
/// Table 205).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoToETarget {
    /// `/R`: the relationship between the current document and the target.
    pub relationship: GoToERelationship,
    /// `/N`: the embedded-file name tree key, for a `/C` target located there.
    pub name: Option<String>,
    /// `/P`: the page or named destination of a `/C` file attachment target.
    pub page: Option<GoToETargetPage>,
    /// `/A`: the annotation index or `/NM` name of a `/C` file attachment
    /// target.
    pub annotation: Option<GoToETargetAnnotation>,
    /// `/T`: an optional nested target dictionary continuing the chain.
    pub target: Option<Box<GoToETarget>>,
}

/// Where a link annotation or `/OpenAction` points (§12.6).
///
/// This is the three-way classification kept for compatibility: `/URI` and
/// `/GoTo` are modelled, and every other action kind is reported by name in
/// [`LinkAction::Other`]. Use [`Document::link_actions`](crate::Document::link_actions)
/// and [`Document::open_action_detail`](crate::Document::open_action_detail)
/// with [`Action`] for the structured `/GoToR`, `/Launch`, `/Thread`, `/Hide`
/// and `/Named` fields.
#[derive(Debug, Clone, PartialEq)]
pub enum LinkAction {
    /// A `/URI` action: an external or web link.
    Uri(String),
    /// A `/GoTo` action: a destination resolved to a page.
    GoTo(Destination),
    /// A `/GoToR`, `/Launch`, `/Thread`, `/Hide`, `/Named` or unknown action,
    /// reported by name rather than misread.
    Other(&'static str),
}

/// A fully read link or `/OpenAction` action (§12.6).
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// A `/URI` action: an external or web link.
    Uri(String),
    /// A `/GoTo` action: a destination resolved to a page in this document.
    GoTo(Destination),
    /// A `/GoToR` action: a destination in another file (§12.6.4.2).
    GoToR {
        /// The remote file's specification name (`/F` or `/UF`).
        file: String,
        /// The destination in the remote document.
        destination: RemoteDestination,
        /// Whether the remote document opens in a new window (`/NewWindow`).
        new_window: bool,
    },
    /// A `/Launch` action: launch an application or open a file (§12.6.4.3).
    Launch {
        /// The file specification name (`/F` or `/UF`).
        file: String,
    },
    /// A `/Thread` action: follow an article thread, optionally in another file
    /// (§12.6.4.6).
    Thread {
        /// The remote file specification name, when the action names one.
        file: Option<String>,
        /// The thread identifier from `/D` (`/I` of the thread dictionary), when
        /// stated.
        thread: Option<String>,
    },
    /// A `/Hide` action: hide or show form fields (§12.6.4.8).
    Hide {
        /// The field names from `/T`; empty means every field.
        fields: Vec<String>,
        /// Whether the fields are hidden (`/H`, default `true`).
        hidden: bool,
    },
    /// A `/Named` action: a named navigation action such as `NextPage`
    /// (§12.6.4.9).
    Named(String),
    /// An action this reader does not model, or a known action with a missing
    /// or malformed required entry, named rather than misread.
    Other(&'static str),
}

/// A link annotation with its full structured action (§12.4, §12.6).
///
/// [`Document::link_actions`](crate::Document::link_actions) returns this form,
/// preserving the `/GoToR`, `/Launch`, `/Thread`, `/Hide` and `/Named` fields
/// that [`Link`]'s compatibility [`LinkAction`] reduces to `Other("other")`.
#[derive(Debug, Clone, PartialEq)]
pub struct LinkDetail {
    /// The annotation's object id, `None` when it sits inline in `/Annots`.
    pub id: Option<ObjectId>,
    /// The link rectangle in page user space.
    pub rect: Rect,
    /// Where the link goes, with the full action structure.
    pub action: Action,
    /// The `/Contents` string, when the annotation carries one.
    pub contents: Option<String>,
}
impl LinkDetail {
    /// Reduce this link to the compatibility [`Link`] holding [`LinkAction`].
    pub fn to_link(&self) -> Link {
        Link {
            id: self.id,
            rect: self.rect,
            action: self.action.to_link_action(),
            contents: self.contents.clone(),
        }
    }
}
impl Action {
    /// The three-way [`LinkAction`] this action reduces to for callers of
    /// [`Document::links`](crate::Document::links) and
    /// [`Document::open_action`](crate::Document::open_action): `/URI` and
    /// `/GoTo` keep their variants, malformed `/URI` or `/GoTo` keep their
    /// reason, and every other action kind is `Other("other")`.
    pub fn to_link_action(&self) -> LinkAction {
        match self {
            Self::Uri(uri) => LinkAction::Uri(uri.clone()),
            Self::GoTo(destination) => LinkAction::GoTo(destination.clone()),
            Self::Other(reason) if matches!(*reason, "none" | "other" | "uri" | "goto") => {
                LinkAction::Other(reason)
            }
            _ => LinkAction::Other("other"),
        }
    }
}
