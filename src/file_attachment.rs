//! Reading `/FileAttachment` annotations (§12.5.6.15).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Object, ObjectId};
use crate::page::Rect;

/// One `/FileAttachment` annotation and its embedded file data.
#[derive(Debug, Clone, PartialEq)]
pub struct FileAttachmentAnnotation {
    /// Zero-based position of the annotation in the page's `/Annots` array.
    pub annotation_index: usize,
    /// The annotation's object id, `None` when it sits inline.
    pub id: Option<ObjectId>,
    /// The icon name from `/Name` (for example `Paperclip`).
    pub icon: Option<String>,
    /// The file name from the `/FS` `/Filespec` (`/UF`, else `/F`).
    pub filename: Option<String>,
    /// The annotation `/Contents` text, when present.
    pub contents: Option<String>,
    /// The annotation rectangle in page user space.
    pub rect: Rect,
    /// The decoded bytes of the `/FS` file specification's `/EF` stream.
    pub data: Vec<u8>,
}

fn text_entry(document: &Document, dict: &crate::Dictionary, key: &[u8]) -> Result<Option<String>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    match document.resolve_shallow(Some(value))? {
        Some(Object::String(text)) => Ok(Some(crate::caps::text(&text)?)),
        _ => Ok(None),
    }
}

impl Document {
    /// The `/FileAttachment` annotations of one page, in `/Annots` order
    /// (§12.5.6.15).
    ///
    /// Each entry follows its `/FS` `/Filespec` to the embedded file stream and
    /// decodes it through the document's decryption and filter pipeline. A
    /// `/FS` that is absent or not a dictionary is refused; other annotation
    /// subtypes are skipped. Out-of-range pages are refused.
    pub fn file_attachment_annotations(
        &self,
        page_index: usize,
    ) -> Result<Vec<FileAttachmentAnnotation>> {
        let page = self.page(page_index)?;
        let entries = self.annotation_entries(&page)?;
        let mut out = Vec::new();
        for (annotation_index, entry) in entries.iter().enumerate() {
            let id = entry.as_reference();
            let Some(Object::Dictionary(dict)) = self.resolve_shallow(Some(entry))? else {
                continue;
            };
            let Some(subtype) = dict.get(b"Subtype") else {
                continue;
            };
            let Some(Object::Name(subtype)) = self.resolve_shallow(Some(subtype))? else {
                continue;
            };
            if subtype.as_slice() != b"FileAttachment" {
                continue;
            }
            let Some(rect_value) = dict.get(b"Rect") else {
                continue;
            };
            let rect = crate::navigate::rect_from_array(self, rect_value)?;
            let icon = match dict.get(b"Name") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::Name(name)) => Some(crate::caps::bytes(&name)?),
                    _ => None,
                },
                None => None,
            };
            let contents = text_entry(self, &dict, b"Contents")?;
            let spec_value = dict
                .get(b"FS")
                .ok_or_else(|| Error::malformed("a FileAttachment has no /FS"))?;
            let Some(Object::Dictionary(spec)) = self.resolve_shallow(Some(spec_value))? else {
                return Err(Error::malformed(
                    "a FileAttachment /FS is not a file specification",
                ));
            };
            let filename = match text_entry(self, &spec, b"UF")? {
                Some(name) => Some(name),
                None => text_entry(self, &spec, b"F")?,
            };
            let data = self.fs_data(&spec)?;
            out.push(FileAttachmentAnnotation {
                annotation_index,
                id,
                icon,
                filename,
                contents,
                rect,
                data,
            });
        }
        Ok(out)
    }

    fn fs_data(&self, spec: &crate::Dictionary) -> Result<Vec<u8>> {
        let Some(ef) = spec.get(b"EF") else {
            return Err(Error::malformed("a file specification has no /EF"));
        };
        let Some(Object::Dictionary(ef)) = self.resolve_shallow(Some(ef))? else {
            return Err(Error::malformed(
                "a file specification /EF is not a dictionary",
            ));
        };
        let Some(entry) = ef.get(b"F").or_else(|| ef.get(b"UF")) else {
            return Err(Error::malformed("a file specification /EF has no stream"));
        };
        let Some(id) = entry.as_reference() else {
            return Err(Error::malformed(
                "a file specification /EF entry is not an indirect stream",
            ));
        };
        self.stream_data(id)
    }
}
