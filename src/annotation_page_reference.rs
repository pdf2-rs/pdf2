//! Annotation `/P` associated page references (§12.5.2 Table 166,
//! §12.5.6.18 Table 190).
//!
//! `/P` is an indirect reference to the page object with which the
//! annotation is associated. The reader validates that the reference names a
//! page dictionary, in the page tree or page-like, and reports the target's
//! page-tree index when it has one.

use alloc::vec::Vec;

use crate::document::{Document, ObjectSource};
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId};

/// One annotation's `/P` associated page reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnnotationPageReference {
    /// The canonical indirect object id of the associated page.
    pub page: ObjectId,
    /// The zero-based index of that page in the page tree, or `None` when the
    /// page-like dictionary is outside the page tree.
    pub page_index: Option<usize>,
}

/// Whether a dictionary is a page object or a page-like dictionary.
///
/// A `/Type /Page` dictionary is a page; a dictionary without `/Type` is
/// treated as page-like when it has no `/Kids` and carries `/MediaBox` or
/// `/Parent`, mirroring the named-page reader's rule.
pub(crate) fn is_page_dictionary(source: &impl ObjectSource, dict: &Dictionary) -> Result<bool> {
    let type_value = match dict.get(b"Type") {
        Some(value) => source.resolve_shallow(Some(value))?,
        None => None,
    };
    Ok(match type_value {
        Some(Object::Name(name)) => name == b"Page",
        Some(Object::Null) | None => {
            !dict.contains_key(b"Kids")
                && (dict.contains_key(b"MediaBox") || dict.contains_key(b"Parent"))
        }
        Some(_) => false,
    })
}

impl Document {
    /// The `/P` associated page references of page `index`'s annotations, in
    /// `/Annots` order (§12.5.2 Table 166, §12.5.6.18 Table 190).
    ///
    /// Each entry is `None` when the annotation has no `/P`, carries an
    /// explicit null, or references a null object. A `/P` that is not an
    /// indirect reference, or whose non-null target is not a page
    /// dictionary, is refused as malformed.
    pub fn page_annotation_page_references(
        &self,
        index: usize,
    ) -> Result<Vec<Option<AnnotationPageReference>>> {
        let entries = self.annotation_dicts(index)?;
        let mut out = Vec::with_capacity(entries.len());
        for (_, dict) in &entries {
            let Some(value) = dict.get(b"P") else {
                out.push(None);
                continue;
            };
            let page_ref = match value {
                Object::Reference(id) => self.canonical_id(*id),
                Object::Null => {
                    out.push(None);
                    continue;
                }
                _ => {
                    return Err(Error::malformed(
                        "an annotation /P must be an indirect reference",
                    ));
                }
            };
            let target = self.resolve_shallow(Some(&Object::Reference(page_ref)))?;
            if matches!(target, Some(Object::Null)) {
                out.push(None);
                continue;
            }
            let page_index =
                self.with_page_indices(|indices| Ok(indices.get(&page_ref).copied()))?;
            if page_index.is_none() {
                match target {
                    Some(Object::Dictionary(page)) if is_page_dictionary(self, &page)? => {}
                    _ => {
                        return Err(Error::malformed(
                            "an annotation /P must reference a page dictionary",
                        ));
                    }
                }
            }
            out.push(Some(AnnotationPageReference {
                page: page_ref,
                page_index,
            }));
        }
        Ok(out)
    }
}
