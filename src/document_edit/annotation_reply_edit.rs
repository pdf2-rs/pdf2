//! Annotation reply threading authoring (`/IRT` and `/RT`, §12.5.3).

use crate::annotation_reply::ReplyKind;
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::Object;

/// How many `/IRT` links a reply chain may follow before it is refused.
const MAX_REPLY_DEPTH: usize = 64;

fn reply_target(
    edit: &MutableDocument,
    items: &[Object],
    target_index: usize,
) -> Result<crate::object::ObjectId> {
    let item = items
        .get(target_index)
        .ok_or_else(|| Error::malformed("target annotation index is past the last annotation"))?;
    match item {
        Object::Reference(id) => match edit.resolve(Some(item))? {
            Some(Object::Dictionary(_)) => Ok(*id),
            _ => Err(Error::malformed(
                "the target annotation is not a dictionary",
            )),
        },
        _ => Err(Error::malformed(
            "the target annotation is not an indirect object",
        )),
    }
}

impl MutableDocument {
    /// Point annotation `annotation_index` on page `index` at `target_index`
    /// with a `/IRT` reply link and a `/RT` relation (§12.5.3 Table 166).
    ///
    /// The target must be another annotation on the same page and an indirect
    /// dictionary; a reply that would close a chain into a cycle is refused.
    /// Any refusal happens before the annotation changes.
    pub fn set_page_annotation_reply(
        &mut self,
        index: usize,
        annotation_index: usize,
        target_index: usize,
        kind: ReplyKind,
    ) -> Result<()> {
        let (_, page_dict) = self.editable_page(index)?;
        let items = self.page_annotations(&page_dict)?;
        if annotation_index >= items.len() {
            return Err(Error::malformed(
                "annotation index is past the last annotation",
            ));
        }
        if annotation_index == target_index {
            return Err(Error::malformed("an annotation cannot reply to itself"));
        }
        let target_id = reply_target(self, &items, target_index)?;
        let own_id = items[annotation_index].as_reference();
        let mut cursor = target_id;
        let mut depth = 0usize;
        loop {
            if own_id == Some(cursor) {
                return Err(Error::malformed(
                    "an annotation reply chain would contain a cycle",
                ));
            }
            let next = match self.get_object(cursor) {
                Ok(Object::Dictionary(dict)) => match dict.get(b"IRT") {
                    Some(Object::Reference(next)) => *next,
                    _ => break,
                },
                _ => break,
            };
            cursor = next;
            depth += 1;
            if depth >= MAX_REPLY_DEPTH {
                return Err(Error::TooMany {
                    what: "an annotation reply chain",
                    limit: MAX_REPLY_DEPTH,
                });
            }
        }
        self.update_annotation(index, annotation_index, |dict| {
            dict.insert("IRT", Object::Reference(target_id));
            dict.insert("RT", Object::name(kind.as_name()));
        })
    }

    /// Remove annotation `annotation_index`'s `/IRT` and `/RT` entries.
    ///
    /// The annotation itself is kept; an out-of-range index is refused.
    pub fn clear_page_annotation_reply(
        &mut self,
        index: usize,
        annotation_index: usize,
    ) -> Result<()> {
        self.update_annotation(index, annotation_index, |dict| {
            dict.remove(b"IRT");
            dict.remove(b"RT");
        })
    }
}
