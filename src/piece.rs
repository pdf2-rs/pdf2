//! Page-piece dictionaries (`/PieceInfo`, §14.5).

use alloc::string::String;
use alloc::vec::Vec;

use crate::date::PdfDate;
use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;

/// One application entry in a page's `/PieceInfo` dictionary (§14.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PagePiece {
    /// The application name key.
    pub application: String,
    /// `/LastModified`, parsed as a PDF date when present.
    pub last_modified: Option<PdfDate>,
    /// The type of `/Private`: dictionary, array, stream, string, integer,
    /// real, boolean, name, null or reference.
    pub private_type: Option<String>,
}

impl Document {
    /// Read one page's `/PieceInfo` application entries (§14.5).
    ///
    /// Returns an empty list when the page has no `/PieceInfo`; a
    /// non-dictionary `/PieceInfo`, a malformed piece dictionary or a malformed
    /// `/LastModified` value is refused.
    pub fn page_piece_info(&self, index: usize) -> Result<Vec<PagePiece>> {
        let Some(page_id) = self.with_pages(|pages| pages.get(index).map(|page| page.id))? else {
            return Err(Error::Malformed {
                what: "page index is past the last page",
                offset: None,
            });
        };
        let Some(page_id) = page_id else {
            return Ok(Vec::new());
        };
        let Some(value) = self.with_object(page_id, |object| {
            Ok(object
                .as_dict()
                .and_then(|dict| dict.get(b"PieceInfo").cloned()))
        })?
        else {
            return Ok(Vec::new());
        };
        self.parse_piece_entries(&value)
    }

    /// Read the catalog's `/PieceInfo` application entries (§14.5).
    ///
    /// Returns an empty list when the catalog has no `/PieceInfo`; a
    /// non-dictionary `/PieceInfo`, a malformed piece dictionary or a malformed
    /// `/LastModified` value is refused.
    pub fn document_piece_info(&self) -> Result<Vec<PagePiece>> {
        let catalog = self.catalog()?;
        let Some(value) = catalog.as_dict().and_then(|dict| dict.get(b"PieceInfo")) else {
            return Ok(Vec::new());
        };
        self.parse_piece_entries(value)
    }

    fn parse_piece_entries(&self, value: &Object) -> Result<Vec<PagePiece>> {
        let pieces = match value {
            Object::Dictionary(dict) => dict.clone(),
            Object::Null => return Ok(Vec::new()),
            Object::Reference(_) => match self.resolve_shallow(Some(value))? {
                Some(Object::Dictionary(dict)) => dict,
                Some(Object::Null) | None => return Ok(Vec::new()),
                _ => return Err(Error::malformed("/PieceInfo must be a dictionary")),
            },
            _ => return Err(Error::malformed("/PieceInfo must be a dictionary")),
        };
        if pieces.entries().len() > 4096 {
            return Err(Error::TooMany {
                what: "/PieceInfo entries",
                limit: 4096,
            });
        }
        let mut out = Vec::with_capacity(pieces.entries().len());
        for (key, value) in pieces.entries() {
            let Some(Object::Dictionary(piece)) = self.resolve_shallow(Some(value))? else {
                return Err(Error::malformed("a /PieceInfo entry must be a dictionary"));
            };
            let last_modified = match piece.get(b"LastModified") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::String(text)) => Some(PdfDate::parse(&crate::caps::text(&text)?)?),
                    _ => return Err(Error::malformed("/LastModified must be a date string")),
                },
                None => None,
            };
            let private_type = match piece.get(b"Private") {
                Some(value) => Some(
                    match self.resolve_shallow(Some(value))? {
                        Some(Object::Dictionary(_)) => "dictionary",
                        Some(Object::Array(_)) => "array",
                        Some(Object::Stream(_)) => "stream",
                        Some(Object::String(_)) => "string",
                        Some(Object::Integer(_)) => "integer",
                        Some(Object::Real(_)) => "real",
                        Some(Object::Boolean(_)) => "boolean",
                        Some(Object::Name(_)) => "name",
                        Some(Object::Reference(_)) => "reference",
                        _ => "null",
                    }
                    .into(),
                ),
                None => None,
            };
            out.push(PagePiece {
                application: crate::caps::bytes(key)?,
                last_modified,
                private_type,
            });
        }
        out.sort_unstable_by(|left, right| left.application.cmp(&right.application));
        Ok(out)
    }
}
