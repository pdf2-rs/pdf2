//! Page `/PieceInfo` authoring (§14.5).

use super::authoring_text::{name_bytes, text_object};
use crate::date::PdfDate;
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

/// Ceiling on `/PieceInfo` application entries, matching the reader.
const MAX_PIECES: usize = 4096;

fn page_pieces(edit: &MutableDocument, page: &Dictionary) -> Result<Dictionary> {
    let Some(value) = page.get(b"PieceInfo") else {
        return Ok(Dictionary::new());
    };
    let pieces = match edit.resolve(Some(value))? {
        Some(Object::Dictionary(dict)) => dict,
        Some(Object::Null) | None => Dictionary::new(),
        _ => return Err(Error::malformed("/PieceInfo must be a dictionary")),
    };
    if pieces.entries().len() > MAX_PIECES {
        return Err(Error::TooMany {
            what: "/PieceInfo entries",
            limit: MAX_PIECES,
        });
    }
    Ok(pieces)
}

impl MutableDocument {
    /// Set one application entry in a page's `/PieceInfo` dictionary (§14.5).
    ///
    /// `application` becomes the entry's name key; `/LastModified` is written
    /// as a PDF date string when present and `/Private` carries the supplied
    /// object (a stream becomes a fresh indirect object, as PDF requires).
    /// `None` removes that field. Other application entries, unknown keys in
    /// the updated piece dictionary, and unrelated page entries are preserved.
    /// All validation runs before the overlay changes.
    pub fn set_page_piece(
        &mut self,
        index: usize,
        application: &str,
        last_modified: Option<&PdfDate>,
        private: Option<Object>,
    ) -> Result<()> {
        let key = name_bytes(
            application,
            "a /PieceInfo application name must not be empty",
        )?;
        let date = match last_modified {
            Some(date) => {
                let text = date.format();
                PdfDate::parse(&text)?;
                Some(text_object(&text)?)
            }
            None => None,
        };
        let (page_id, mut page) = self.editable_page(index)?;
        let mut pieces = page_pieces(self, &page)?;
        let mut piece = match pieces.get(&key) {
            Some(value) => match self.resolve(Some(value))? {
                Some(Object::Dictionary(dict)) => dict,
                _ => return Err(Error::malformed("a /PieceInfo entry must be a dictionary")),
            },
            None => {
                if pieces.entries().len() >= MAX_PIECES {
                    return Err(Error::TooMany {
                        what: "/PieceInfo entries",
                        limit: MAX_PIECES,
                    });
                }
                Dictionary::new()
            }
        };
        match date {
            Some(value) => {
                piece.insert("LastModified", value);
            }
            None => {
                piece.remove(b"LastModified");
            }
        }
        match private {
            Some(Object::Stream(stream)) => {
                let id = self.try_add_object(Object::Stream(stream))?;
                piece.insert("Private", Object::Reference(id));
            }
            Some(value) => {
                piece.insert("Private", value);
            }
            None => {
                piece.remove(b"Private");
            }
        }
        pieces.insert(key, Object::Dictionary(piece));
        page.insert("PieceInfo", Object::Dictionary(pieces));
        self.set_object(page_id, Object::Dictionary(page));
        Ok(())
    }

    /// Remove one application entry from a page's `/PieceInfo` dictionary.
    ///
    /// An absent page `/PieceInfo` or application entry is left untouched; a
    /// malformed `/PieceInfo` or entry is refused. Other application entries
    /// and unrelated page entries are preserved, and removing the last entry
    /// drops `/PieceInfo` from the page.
    pub fn clear_page_piece(&mut self, index: usize, application: &str) -> Result<()> {
        let key = name_bytes(
            application,
            "a /PieceInfo application name must not be empty",
        )?;
        let (page_id, mut page) = self.editable_page(index)?;
        let mut pieces = page_pieces(self, &page)?;
        if pieces.remove(&key).is_none() {
            return Ok(());
        }
        if pieces.entries().is_empty() {
            page.remove(b"PieceInfo");
        } else {
            page.insert("PieceInfo", Object::Dictionary(pieces));
        }
        self.set_object(page_id, Object::Dictionary(page));
        Ok(())
    }

    /// Remove a page's `/PieceInfo` dictionary while preserving other entries.
    pub fn clear_page_piece_info(&mut self, index: usize) -> Result<()> {
        let (page_id, mut page) = self.editable_page(index)?;
        if page.remove(b"PieceInfo").is_some() {
            self.set_object(page_id, Object::Dictionary(page));
        }
        Ok(())
    }
}
