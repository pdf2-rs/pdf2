//! Text annotation icon (`/Name`) and initially-open (`/Open`) state
//! (§12.5.6.4).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;

/// Standard icon names accepted by a `/Text` annotation's `/Name` entry.
pub const TEXT_ANNOTATION_ICONS: [&str; 7] = [
    "Comment",
    "Key",
    "Note",
    "Help",
    "NewParagraph",
    "Paragraph",
    "Insert",
];

/// One `/Text` annotation's icon and initially-open state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextAnnotationState {
    /// The `/Name` standard icon, defaulting to `Note` when absent.
    pub icon: String,
    /// The `/Open` initially-open flag, defaulting to `false` when absent.
    pub open: bool,
}

impl Default for TextAnnotationState {
    fn default() -> Self {
        Self {
            icon: String::from("Note"),
            open: false,
        }
    }
}

impl Document {
    /// Read every `/Text` annotation's icon and initially-open state on page
    /// `index`, in `/Annots` order.
    ///
    /// Non-`Text` annotations contribute `None`. A missing `/Name` or `/Open`
    /// reads as `Note` or `false`; a non-name `/Name`, a non-boolean `/Open`
    /// and a `/Name` outside [`TEXT_ANNOTATION_ICONS`] are refused as
    /// malformed, and names are bounded by the crate's name-text cap.
    pub fn page_text_annotation_states(
        &self,
        index: usize,
    ) -> Result<Vec<Option<TextAnnotationState>>> {
        let mut out = Vec::new();
        for (_, dict) in self.annotation_dicts(index)? {
            let subtype = match dict.get(b"Subtype") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::Name(name)) => Some(crate::caps::bytes(&name)?),
                    _ => None,
                },
                None => None,
            };
            if subtype.as_deref() != Some("Text") {
                out.push(None);
                continue;
            }
            let icon = match dict.get(b"Name") {
                None => String::from("Note"),
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::Name(name)) => {
                        let icon = crate::caps::bytes(&name)?;
                        if !TEXT_ANNOTATION_ICONS.contains(&icon.as_str()) {
                            return Err(Error::malformed(
                                "a Text annotation /Name must be a standard icon",
                            ));
                        }
                        icon
                    }
                    Some(Object::Null) | None => String::from("Note"),
                    _ => return Err(Error::malformed("a Text annotation /Name must be a name")),
                },
            };
            let open = match dict.get(b"Open") {
                None => false,
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::Boolean(open)) => open,
                    Some(Object::Null) | None => false,
                    _ => {
                        return Err(Error::malformed(
                            "a Text annotation /Open must be a boolean",
                        ));
                    }
                },
            };
            out.push(Some(TextAnnotationState { icon, open }));
        }
        Ok(out)
    }
}
