//! Catalog, page and form write helpers that build on the public overlay API.

use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Object, PdfString};
use alloc::vec::Vec;

impl MutableDocument {
    /// Set the catalog's `/Lang` entry (§14.9.2) through the incremental overlay.
    pub fn set_document_language(&mut self, language: &str) -> Result<()> {
        let root_id = match self.base().trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => return Err(Error::malformed("/Root must be an indirect object")),
        };
        let mut catalog = self
            .get_object(root_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
        let mut string = PdfString::literal(Vec::new());
        string.set_text_value(language);
        catalog.insert("Lang", Object::String(string));
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Set a page's `/UserUnit` (§7.7.3.4) through the incremental overlay.
    ///
    /// The value must be finite and positive; a direct page (no object id) or
    /// an out-of-range index is refused.
    pub fn set_page_user_unit(&mut self, index: usize, unit: f64) -> Result<()> {
        if !unit.is_finite() || unit <= 0.0 {
            return Err(Error::malformed("/UserUnit must be positive"));
        }
        let page = self.page(index)?;
        let id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to edit"))?;
        let mut dict = self
            .get_object(id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the page object is not a dictionary"))?;
        dict.insert("UserUnit", Object::Real(unit));
        self.set_object(id, Object::Dictionary(dict));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::MutableDocument;
    use crate::Object;
    use crate::document::Document;

    fn opened() -> Document {
        Document::open(include_bytes!("../tests/fixtures/text.pdf")).expect("open")
    }

    #[test]
    fn document_language_round_trips() {
        let mut edit = MutableDocument::new(opened());
        edit.set_document_language("de-DE").expect("set language");
        let saved = edit.save_incremental().expect("save");
        let reopened = Document::open(&saved[..]).expect("reopen");
        let catalog = reopened.catalog().expect("catalog");
        let Some(Object::String(text)) = catalog.as_dict().and_then(|dict| dict.get(b"Lang"))
        else {
            panic!("catalog /Lang missing");
        };
        assert_eq!(text.text_value(), "de-DE");
    }

    #[test]
    fn page_user_unit_round_trips_and_refuses_non_positive_values() {
        let mut edit = MutableDocument::new(opened());
        assert!(edit.set_page_user_unit(0, 0.0).is_err());
        assert!(edit.set_page_user_unit(0, f64::NAN).is_err());
        edit.set_page_user_unit(0, 2.5).expect("set user unit");
        let saved = edit.save_incremental().expect("save");
        let reopened = Document::open(&saved[..]).expect("reopen");
        let page = reopened.page(0).expect("page");
        assert_eq!(reopened.page_user_unit(&page).expect("unit"), 2.5);
    }
}
