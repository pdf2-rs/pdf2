//! Composite (Type 0) CID font arrays: `/W` widths and `/DescendantFonts`,
//! read in place and resolved entry by entry.

use alloc::vec;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

/// Most entries one `/W` array may hold. A direct array is capped before any
/// entry is touched, so a tiny crafted file cannot make the parser walk an
/// oversized array of references.
const MAX_WIDTH_ENTRIES: usize = 4096;

/// A CID's advance width, from `/W` with `/DW` as the default (9.7.4.3).
#[derive(Debug, Clone)]
pub(super) struct Widths {
    /// `/DW`, in thousandths of an em.
    default: f64,
    /// `/W` entries: first CID, last CID, widths in order.
    runs: Vec<(u32, u32, Vec<f64>)>,
}

impl Widths {
    /// The advance for `cid`, in thousandths of an em.
    ///
    /// `/W` runs are sorted by their first CID when parsed, so the lookup is a
    /// binary search instead of a linear scan over every declared range — a
    /// large CJK font can declare thousands of runs and a page hits one per
    /// glyph.
    pub(super) fn width(&self, cid: u32) -> f64 {
        let index = self.runs.partition_point(|(first, _, _)| *first <= cid);
        let Some((first, last, widths)) = index.checked_sub(1).map(|pos| &self.runs[pos]) else {
            return self.default;
        };
        if cid > *last {
            return self.default;
        }
        // A range form (`c_first c_last w`) stores one width for every CID in
        // the span; an array form lists one width per CID.
        if widths.len() == 1 {
            return widths[0];
        }
        let offset = usize::try_from(cid - first).unwrap_or(usize::MAX);
        widths.get(offset).copied().unwrap_or(self.default)
    }
}

/// Read the first `/DescendantFonts` entry without resolving the rest of a
/// direct array. Resolving a direct array clones every referenced object, so a
/// list whose trailing entries point at a large (or missing) object must not
/// be expanded when only its first entry is ever used.
pub(super) fn first_descendant(
    document: &Document,
    dict: &Dictionary,
) -> Result<Option<Dictionary>> {
    let Some(descendants) = dict.get(b"DescendantFonts") else {
        return Ok(None);
    };
    let owned;
    let items: &[Object] = match descendants {
        Object::Array(items) => items.as_slice(),
        Object::Reference(id) => {
            owned = document.get_object(*id)?;
            let Object::Array(items) = &owned else {
                return Err(Error::Malformed {
                    what: "/DescendantFonts must be an array",
                    offset: None,
                });
            };
            items.as_slice()
        }
        _ => {
            return Err(Error::Malformed {
                what: "/DescendantFonts must be an array",
                offset: None,
            });
        }
    };
    let Some(first) = items.first() else {
        return Ok(None);
    };
    let first = match first {
        Object::Reference(id) => document.get_object(*id)?,
        other => other.clone(),
    };
    Ok(match first {
        Object::Dictionary(descendant) => Some(descendant),
        _ => None,
    })
}

/// `/W` and `/DW` from the descendant CIDFont dictionary (9.7.4.3).
///
/// A direct `/W` array is borrowed in place and only the entry being read is
/// resolved: calling [`Document::resolve`] on the array first clones every
/// referenced object it names, so a small crafted array repeating a reference
/// could expand quadratically before the first malformed entry was rejected.
pub(super) fn parse_widths(document: &Document, descendant: Option<&Dictionary>) -> Result<Widths> {
    let mut widths = Widths {
        default: 1000.0,
        runs: Vec::new(),
    };
    let Some(descendant) = descendant else {
        return Ok(widths);
    };
    if let Some(default) = descendant.get(b"DW") {
        widths.default = entry_number(document, Some(default), "/DW must be a number")?;
    }
    let Some(w_array) = descendant.get(b"W") else {
        return Ok(widths);
    };
    let owned;
    let items: &[Object] = match w_array {
        Object::Array(items) => items.as_slice(),
        Object::Reference(id) => {
            owned = document.get_object(*id)?;
            let Object::Array(items) = &owned else {
                return Err(Error::Malformed {
                    what: "/W must be an array",
                    offset: None,
                });
            };
            items.as_slice()
        }
        _ => {
            return Err(Error::Malformed {
                what: "/W must be an array",
                offset: None,
            });
        }
    };
    if items.len() > MAX_WIDTH_ENTRIES {
        return Err(Error::TooMany {
            what: "/W entries",
            limit: MAX_WIDTH_ENTRIES,
        });
    }
    let mut index = 0;
    while index < items.len() {
        let Some(first) = entry_integer(document, items.get(index))? else {
            return Err(Error::Malformed {
                what: "/W entries start with a CID",
                offset: None,
            });
        };
        let first = u32::try_from(first).map_err(|_| Error::Malformed {
            what: "/W CIDs must not be negative",
            offset: None,
        })?;
        let Some(next_item) = items.get(index + 1) else {
            return Err(malformed_entry());
        };
        let next_owned;
        let next: &Object = match next_item {
            Object::Reference(id) => {
                next_owned = document.get_object(*id)?;
                &next_owned
            }
            other => other,
        };
        match next {
            Object::Array(list) => {
                let mut run = Vec::with_capacity(list.len());
                for item in list {
                    run.push(entry_number(
                        document,
                        Some(item),
                        "/W entries must be numbers",
                    )?);
                }
                let last = first
                    .saturating_add(u32::try_from(run.len().saturating_sub(1)).unwrap_or(u32::MAX));
                widths.runs.push((first, last, run));
                index += 2;
            }
            Object::Integer(last) => {
                let width =
                    entry_number(document, items.get(index + 2), "/W entries must be numbers")?;
                let last = u32::try_from(*last).map_err(|_| Error::Malformed {
                    what: "/W CIDs must not be negative",
                    offset: None,
                })?;
                widths.runs.push((first, last, vec![width]));
                index += 3;
            }
            _ => return Err(malformed_entry()),
        }
    }
    widths.runs.sort_by_key(|(first, ..)| *first);
    Ok(widths)
}

fn malformed_entry() -> Error {
    Error::Malformed {
        what: "/W entry is neither an array nor a range",
        offset: None,
    }
}

/// A numeric entry, borrowing an indirect target instead of cloning it. A
/// crafted width reference to a large object is only inspected, not copied.
fn entry_number(document: &Document, item: Option<&Object>, what: &'static str) -> Result<f64> {
    let value = match item {
        None => None,
        Some(Object::Reference(id)) => document.with_object(*id, |object| Ok(object.as_real()))?,
        Some(object) => object.as_real(),
    };
    value.ok_or(Error::Malformed { what, offset: None })
}

/// An integer entry, borrowing an indirect target instead of cloning it.
fn entry_integer(document: &Document, item: Option<&Object>) -> Result<Option<i64>> {
    match item {
        None => Ok(None),
        Some(Object::Reference(id)) => document.with_object(*id, |object| Ok(object.as_integer())),
        Some(object) => Ok(object.as_integer()),
    }
}
