//! `/Launch` action `/Win` platform dictionary details (§12.6.4.6,
//! Table 207 and Table 208).
//!
//! The platform-specific `/Win` dictionary is read and authored in parallel
//! types so the existing [`LaunchActionDetail`](crate::LaunchActionDetail)
//! keeps its shape.

use alloc::string::String;
use alloc::vec::Vec;

use crate::action_detail::MAX_ACTION_ENTRIES;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

/// The operation a Windows launch request performs (§12.6.4.6, Table 208
/// `/O`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchWinOperation {
    /// `open`: open the document.
    Open,
    /// `print`: print the document.
    Print,
}

impl LaunchWinOperation {
    /// The ASCII string written for `/O`.
    fn as_bytes(self) -> &'static [u8] {
        match self {
            Self::Open => b"open",
            Self::Print => b"print",
        }
    }
}

/// A `/Launch` action's `/Win` platform dictionary (§12.6.4.6, Table 208).
///
/// Read with [`Document::page_annotation_launch_win_details`] or
/// [`Document::open_action_launch_win_detail`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchWinDetail {
    /// `/F`: the application or document file name in Windows pathname
    /// format. This is a simple string, not a file specification dictionary.
    pub file: String,
    /// `/D`: the default directory in DOS syntax.
    pub directory: Option<String>,
    /// `/O`: the operation to perform; absent means the `open` default.
    pub operation: Option<LaunchWinOperation>,
    /// `/P`: the parameter string passed to the application.
    pub parameters: Option<String>,
}

impl Document {
    /// The `/Win` dictionaries of the page's `/Launch` link actions, in
    /// `/Annots` order (§12.4, §12.6.4.6 Tables 207 and 208).
    ///
    /// Every `/Annots` entry contributes one item: `Some` when the entry is a
    /// `/Link` annotation whose `/A` action has `/S /Launch` and a `/Win`
    /// dictionary, and `None` for every other annotation, link action or
    /// launch action without `/Win`. A non-dictionary `/Win`, a missing or
    /// malformed `/F`, a non-string `/D` or `/P`, an invalid `/O`, an
    /// oversized `/Win` dictionary and an oversized action dictionary are
    /// refused as malformed or too large.
    pub fn page_annotation_launch_win_details(
        &self,
        index: usize,
    ) -> Result<Vec<Option<LaunchWinDetail>>> {
        let page = self.page(index)?;
        let entries = self.annotation_entries(&page)?;
        let mut out = Vec::with_capacity(entries.len());
        for entry in &entries {
            out.push(self.launch_win_of(entry)?);
        }
        Ok(out)
    }

    /// The catalog's `/OpenAction` `/Win` dictionary when it is a `/Launch`
    /// action (§12.3.2, §12.6.4.6 Tables 207 and 208).
    ///
    /// Returns `None` when `/OpenAction` is absent, null, a destination, a
    /// non-`/Launch` action or a launch action without `/Win`. A malformed
    /// `/Win` is refused as malformed or too large.
    pub fn open_action_launch_win_detail(&self) -> Result<Option<LaunchWinDetail>> {
        let root = match self.trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => {
                return Err(Error::Malformed {
                    what: "trailer /Root must be an indirect reference",
                    offset: None,
                });
            }
        };
        let Some(open) = self.with_object(root, |object| {
            let Object::Dictionary(catalog) = object else {
                return Err(Error::Malformed {
                    what: "catalog /Root is not a dictionary",
                    offset: None,
                });
            };
            Ok(catalog.get(b"OpenAction").cloned())
        })?
        else {
            return Ok(None);
        };
        let Some(Object::Dictionary(action)) = self.resolve_shallow(Some(&open))? else {
            return Ok(None);
        };
        if !is_launch_action(self, &action)? {
            return Ok(None);
        }
        if action.entries().len() > MAX_ACTION_ENTRIES {
            return Err(Error::TooMany {
                what: "a /Launch action dictionary's entries",
                limit: MAX_ACTION_ENTRIES,
            });
        }
        launch_win_from_action(self, &action)
    }

    fn launch_win_of(&self, entry: &Object) -> Result<Option<LaunchWinDetail>> {
        let Some(Object::Dictionary(dict)) = self.resolve_shallow(Some(entry))? else {
            return Ok(None);
        };
        let subtype = self.resolve_shallow(dict.get(b"Subtype"))?;
        let Some(Object::Name(name)) = subtype else {
            return Ok(None);
        };
        if name.as_slice() != b"Link" {
            return Ok(None);
        }
        let Some(action_value) = dict.get(b"A") else {
            return Ok(None);
        };
        let Some(Object::Dictionary(action)) = self.resolve_shallow(Some(action_value))? else {
            return Ok(None);
        };
        if !is_launch_action(self, &action)? {
            return Ok(None);
        }
        if action.entries().len() > MAX_ACTION_ENTRIES {
            return Err(Error::TooMany {
                what: "a /Launch action dictionary's entries",
                limit: MAX_ACTION_ENTRIES,
            });
        }
        launch_win_from_action(self, &action)
    }
}

fn is_launch_action(document: &Document, action: &Dictionary) -> Result<bool> {
    let kind = document.resolve_shallow(action.get(b"S"))?;
    Ok(kind.as_ref().and_then(Object::as_name) == Some(b"Launch".as_slice()))
}

fn launch_win_from_action(
    document: &Document,
    action: &Dictionary,
) -> Result<Option<LaunchWinDetail>> {
    let Some(value) = action.get(b"Win") else {
        return Ok(None);
    };
    let win = match document.resolve_shallow(Some(value))? {
        None | Some(Object::Null) => return Ok(None),
        Some(Object::Dictionary(win)) => win,
        Some(_) => {
            return Err(Error::malformed(
                "a /Launch action /Win must be a dictionary",
            ));
        }
    };
    if win.entries().len() > MAX_ACTION_ENTRIES {
        return Err(Error::TooMany {
            what: "a /Launch action /Win dictionary's entries",
            limit: MAX_ACTION_ENTRIES,
        });
    }
    let file = match win_text(document, &win, b"F", "a /Launch action /Win /F")? {
        Some(file) if !file.is_empty() => file,
        Some(_) => {
            return Err(Error::malformed(
                "a /Launch action /Win /F file name is empty",
            ));
        }
        None => {
            return Err(Error::malformed(
                "a /Launch action /Win needs an /F file name",
            ));
        }
    };
    let directory = win_text(document, &win, b"D", "a /Launch action /Win /D")?;
    let parameters = win_text(document, &win, b"P", "a /Launch action /Win /P")?;
    let operation = win_operation(document, &win)?;
    Ok(Some(LaunchWinDetail {
        file,
        directory,
        operation,
        parameters,
    }))
}

fn win_text(
    document: &Document,
    win: &Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<String>> {
    let Some(value) = win.get(key) else {
        return Ok(None);
    };
    match document.resolve_shallow(Some(value))? {
        None | Some(Object::Null) => Ok(None),
        Some(Object::String(string)) => Ok(Some(crate::caps::text(&string)?)),
        Some(_) => Err(Error::malformed(what)),
    }
}

fn win_operation(document: &Document, win: &Dictionary) -> Result<Option<LaunchWinOperation>> {
    let Some(value) = win.get(b"O") else {
        return Ok(None);
    };
    let string = match document.resolve_shallow(Some(value))? {
        None | Some(Object::Null) => return Ok(None),
        Some(Object::String(string)) => string,
        Some(_) => {
            return Err(Error::malformed(
                "a /Launch action /Win /O must be an ASCII string",
            ));
        }
    };
    let bytes = string.as_bytes();
    if bytes.len() > crate::caps::MAX_TEXT_BYTES {
        return Err(Error::TooMany {
            what: "a /Launch action /Win /O operation",
            limit: crate::caps::MAX_TEXT_BYTES,
        });
    }
    match bytes {
        b"open" => Ok(Some(LaunchWinOperation::Open)),
        b"print" => Ok(Some(LaunchWinOperation::Print)),
        _ => Err(Error::malformed(
            "a /Launch action /Win /O must be the ASCII string open or print",
        )),
    }
}

/// Write the `/O` value for one operation.
pub(crate) fn launch_win_operation_bytes(operation: LaunchWinOperation) -> &'static [u8] {
    operation.as_bytes()
}
