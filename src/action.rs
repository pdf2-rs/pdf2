//! Link actions (§12.6): where a link or `/OpenAction` goes.

use alloc::string::String;
use alloc::vec::Vec;

use crate::navigate::{Destination, DestinationKind};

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

/// Where a link annotation or `/OpenAction` points (§12.6).
#[derive(Debug, Clone, PartialEq)]
pub enum LinkAction {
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
