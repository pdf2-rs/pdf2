//! Catalog `/ViewerPreferences` page-boundary authoring (§12.2, Table 150).

use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

impl MutableDocument {
    /// Write the viewer page-boundary preferences (`/ViewArea`, `/ViewClip`,
    /// `/PrintArea`, `/PrintClip`) into the catalog's `/ViewerPreferences`
    /// dictionary, preserving any other preference entries.
    ///
    /// Each name must be `MediaBox`, `CropBox`, `BleedBox`, `TrimBox` or
    /// `ArtBox`; `None` removes that entry. Validation happens before the
    /// catalog changes, so a refused name leaves the document untouched.
    pub fn set_viewer_boundary_preferences(
        &mut self,
        preferences: &crate::viewer_boundary::ViewerBoundaryPreferences,
    ) -> Result<()> {
        let root_id = match self.base().trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => return Err(Error::malformed("/Root must be an indirect object")),
        };
        let mut catalog = self
            .get_object(root_id)?
            .as_dict()
            .cloned()
            .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))?;
        let mut dict = match catalog.get(b"ViewerPreferences") {
            Some(value) => match self.resolve(Some(value))? {
                Some(Object::Dictionary(dict)) => dict,
                _ => Dictionary::new(),
            },
            None => Dictionary::new(),
        };
        crate::viewer_boundary::write_into(&mut dict, preferences)?;
        if dict.entries().is_empty() {
            catalog.remove(b"ViewerPreferences");
        } else {
            catalog.insert("ViewerPreferences", Object::Dictionary(dict));
        }
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }
}
