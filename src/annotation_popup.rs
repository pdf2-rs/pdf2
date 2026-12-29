//! Annotation popup links (`/Popup` and `/Parent`, §12.5.3 Table 166).

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};

/// One annotation's popup links on its page.
///
/// A parent annotation carries `/Popup` naming a [`Popup`](crate::AnnotationDetail)
/// annotation; the popup annotation carries the reciprocal `/Parent`. Either
/// direction may be absent, so both links are optional.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnotationPopup {
    /// The `/Popup` target object id, when this annotation names a popup.
    pub popup: Option<ObjectId>,
    /// The `/Popup` target's index among the page's annotations.
    pub popup_index: Option<usize>,
    /// The `/Parent` target object id, when this annotation is a popup.
    pub parent: Option<ObjectId>,
    /// The `/Parent` target's index among the page's annotations.
    pub parent_index: Option<usize>,
}

fn popup_reference(
    dict: &crate::object::Dictionary,
    key: &[u8],
    what: &'static str,
) -> Result<Option<ObjectId>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match value {
        Object::Reference(id) => Ok(Some(*id)),
        Object::Null => Ok(None),
        _ => Err(Error::malformed(what)),
    }
}

impl Document {
    /// The `/Popup` and `/Parent` links of the page's annotations, in
    /// `/Annots` order.
    ///
    /// Each entry is `None` when the annotation carries neither link. Only a
    /// `/Subtype /Popup` annotation's `/Parent` is a popup link; a widget's
    /// `/Parent` names its form field (12.7.3) and is not reported. A link
    /// that is not an indirect reference is refused as malformed; a reference
    /// to an annotation on another page has an id but no same-page index.
    pub fn page_annotation_popups(&self, index: usize) -> Result<Vec<Option<AnnotationPopup>>> {
        let entries = self.annotation_dicts(index)?;
        let mut out = Vec::with_capacity(entries.len());
        let mut indices: Option<BTreeMap<ObjectId, usize>> = None;
        for (_, dict) in &entries {
            let popup = popup_reference(
                dict,
                b"Popup",
                "an annotation /Popup must be an indirect reference",
            )?;
            let is_popup = matches!(
                self.resolve_shallow(dict.get(b"Subtype"))?,
                Some(Object::Name(name)) if name.as_slice() == b"Popup"
            );
            let parent = if is_popup {
                popup_reference(
                    dict,
                    b"Parent",
                    "an annotation /Parent must be an indirect reference",
                )?
            } else {
                None
            };
            if popup.is_none() && parent.is_none() {
                out.push(None);
                continue;
            }
            let indices = indices.get_or_insert_with(|| {
                let mut map = BTreeMap::new();
                for (position, (entry_id, _)) in entries.iter().enumerate() {
                    if let Some(id) = entry_id {
                        map.entry(*id).or_insert(position);
                    }
                }
                map
            });
            out.push(Some(AnnotationPopup {
                popup,
                popup_index: popup.and_then(|id| indices.get(&id).copied()),
                parent,
                parent_index: parent.and_then(|id| indices.get(&id).copied()),
            }));
        }
        Ok(out)
    }
}
