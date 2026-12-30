//! Annotation `/RC` rich-text strings (§12.5.2 Table 164, §12.5.6).
//!
//! A markup annotation's `/RC` entry carries the XHTML fragment an editor
//! shows instead of the plain `/Contents` text. The standard allows either a
//! PDF text string or a stream holding the text (§12.5.6).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, PdfString};

/// Maximum accepted `/RC` text length in bytes, matching the crate's text
/// string cap.
pub const MAX_RICH_TEXT_BYTES: usize = crate::caps::MAX_TEXT_BYTES;

/// One annotation's decoded `/RC` rich-text string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnotationRichText {
    /// The decoded XHTML fragment.
    pub text: String,
    /// Whether `/RC` was stored as a stream rather than a text string.
    pub from_stream: bool,
}

impl Document {
    /// The `/RC` rich-text strings of the page's annotations, in `/Annots`
    /// order.
    ///
    /// An absent or `null` entry reads as `None`. A text string is decoded
    /// with the crate's PDF text-string rules; an indirect reference to
    /// either form is resolved. A stream is decoded through the document's
    /// filter chain with an explicit ceiling of 8,194 bytes (the encoded size
    /// of a [`MAX_RICH_TEXT_BYTES`]-byte text string), then read as a PDF text
    /// string capped at [`MAX_RICH_TEXT_BYTES`] bytes. Any other type,
    /// malformed stream and over-cap text or stream is refused.
    pub fn page_annotation_rich_text(
        &self,
        index: usize,
    ) -> Result<Vec<Option<AnnotationRichText>>> {
        let entries = self.annotation_dicts(index)?;
        let mut out = Vec::with_capacity(entries.len());
        for (_, dict) in entries {
            let Some(value) = dict.get(b"RC") else {
                out.push(None);
                continue;
            };
            let rich_text = match self.resolve_shallow(Some(value))? {
                None | Some(Object::Null) => None,
                Some(Object::String(text)) => Some(AnnotationRichText {
                    text: crate::caps::text(&text)?,
                    from_stream: false,
                }),
                Some(Object::Stream(stream)) => {
                    let bytes = self
                        .decode_stream_with_limit(&stream, crate::caps::MAX_ENCODED_TEXT_BYTES)?;
                    let text = PdfString::literal(bytes);
                    Some(AnnotationRichText {
                        text: crate::caps::text(&text)?,
                        from_stream: true,
                    })
                }
                Some(_) => {
                    return Err(Error::malformed(
                        "an annotation /RC must be a text string or stream",
                    ));
                }
            };
            out.push(rich_text);
        }
        Ok(out)
    }
}
