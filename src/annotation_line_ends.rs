//! Annotation line endings (`/LE`, §12.5.4 Table 176).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

/// The line ending styles accepted by `/LE` (§12.5.4 Table 176).
pub const LINE_ENDINGS: [&str; 10] = [
    "Square",
    "Circle",
    "Diamond",
    "OpenArrow",
    "ClosedArrow",
    "None",
    "Butt",
    "ROpenArrow",
    "RClosedArrow",
    "Slash",
];

/// The `/LE` line ending styles at the start and end of a line annotation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineEndings {
    /// The starting point's line ending style.
    pub start: String,
    /// The ending point's line ending style.
    pub end: String,
}

/// Read one annotation dictionary's `/LE` line endings (§12.5.4 Table 176).
///
/// Returns `Ok(None)` when `/LE` is absent or null; a non-array value, an
/// array whose length is not two, a non-name entry, or a name outside
/// [`LINE_ENDINGS`] is refused as malformed.
pub(crate) fn annotation_line_endings(
    document: &Document,
    dict: &Dictionary,
) -> Result<Option<LineEndings>> {
    let Some(value) = dict.get(b"LE") else {
        return Ok(None);
    };
    let items = match document.resolve_shallow(Some(value))? {
        None | Some(Object::Null) => return Ok(None),
        Some(Object::Array(items)) => items,
        Some(_) => {
            return Err(Error::malformed("an annotation /LE must be an array"));
        }
    };
    if items.len() != 2 {
        return Err(Error::malformed(
            "an annotation /LE must hold exactly two names",
        ));
    }
    let mut names = Vec::with_capacity(2);
    for item in &items {
        let value = document.resolve_shallow(Some(item))?;
        let Some(Object::Name(name)) = value else {
            return Err(Error::malformed("an annotation /LE entry must be a name"));
        };
        let name = crate::caps::bytes(&name)?;
        if !LINE_ENDINGS.contains(&name.as_str()) {
            return Err(Error::malformed("an annotation /LE name is not standard"));
        }
        names.push(name);
    }
    let end = names.pop().expect("two names");
    let start = names.pop().expect("two names");
    Ok(Some(LineEndings { start, end }))
}

impl Document {
    /// The `/LE` line endings of the page's annotations, in `/Annots` order.
    ///
    /// An annotation without `/LE` contributes `None`; a non-array value, an
    /// array whose length is not two, or a name outside [`LINE_ENDINGS`] is
    /// refused as malformed.
    pub fn page_annotation_line_endings(&self, index: usize) -> Result<Vec<Option<LineEndings>>> {
        let entries = self.annotation_dicts(index)?;
        let mut out = Vec::with_capacity(entries.len());
        for (_, dict) in entries {
            out.push(annotation_line_endings(self, &dict)?);
        }
        Ok(out)
    }
}
