//! Link annotations whose destination is named (§12.3.2, §12.4).

use alloc::vec;
use alloc::vec::Vec;

use super::annotation_edit::validated_link_rect;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, PdfString};

impl MutableDocument {
    /// Add a `/Link` annotation whose `/Dest` names a named destination.
    ///
    /// The name is written as a text string and must be non-empty and within
    /// the text cap; `rect` must be finite and have positive area after
    /// normalising. The destination itself may be authored before or after
    /// the link. The page's `/Annots` entry is capped at 4096 annotations.
    pub fn add_named_destination_link_annotation(
        &mut self,
        index: usize,
        rect: crate::Rect,
        name: &str,
    ) -> Result<ObjectId> {
        if name.is_empty() {
            return Err(Error::malformed("a named destination must not be empty"));
        }
        crate::caps::check_text(name)?;
        let mut destination = PdfString::literal(Vec::new());
        destination.set_text_value(name);
        let rect = validated_link_rect(rect)?;
        let (page_id, mut page_dict) = self.editable_page(index)?;
        let mut items = self.page_annotations(&page_dict)?;
        if items.len() >= 4096 {
            return Err(Error::TooMany {
                what: "page annotation entries",
                limit: 4096,
            });
        }
        let mut annot = Dictionary::new();
        annot.insert("Type", Object::name("Annot"));
        annot.insert("Subtype", Object::name("Link"));
        annot.insert(
            "Rect",
            Object::Array(vec![
                Object::Real(rect.x0),
                Object::Real(rect.y0),
                Object::Real(rect.x1),
                Object::Real(rect.y1),
            ]),
        );
        annot.insert(
            "Border",
            Object::Array(vec![
                Object::Integer(0),
                Object::Integer(0),
                Object::Integer(0),
            ]),
        );
        annot.insert("Dest", Object::String(destination));
        let annot_id = self.try_add_object(Object::Dictionary(annot))?;
        items.push(Object::Reference(annot_id));
        page_dict.insert("Annots", Object::Array(items));
        self.set_object(page_id, Object::Dictionary(page_dict));
        Ok(annot_id)
    }
}
