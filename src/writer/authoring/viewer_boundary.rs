//! Catalog `/ViewerPreferences` page-boundary authoring for new documents
//! (§12.2, Table 150).

use crate::error::Result;
use crate::object::{Dictionary, Object};
use crate::viewer_boundary::ViewerBoundaryPreferences;

use super::DocumentBuilder;

impl DocumentBuilder {
    /// Write the viewer page-boundary preferences (`/ViewArea`, `/ViewClip`,
    /// `/PrintArea`, `/PrintClip`) into the catalog's `/ViewerPreferences`
    /// dictionary, preserving any other preference entries already written.
    ///
    /// Each name must be `MediaBox`, `CropBox`, `BleedBox`, `TrimBox` or
    /// `ArtBox`; `None` removes that entry. A refused name leaves the builder
    /// unchanged.
    pub fn set_viewer_boundary_preferences(
        &mut self,
        preferences: &ViewerBoundaryPreferences,
    ) -> Result<()> {
        let mut dict = match self.catalog_dictionary_mut()?.get(b"ViewerPreferences") {
            Some(Object::Dictionary(dict)) => dict.clone(),
            _ => Dictionary::new(),
        };
        crate::viewer_boundary::write_into(&mut dict, preferences)?;
        let catalog = self.catalog_dictionary_mut()?;
        if dict.entries().is_empty() {
            catalog.remove(b"ViewerPreferences");
        } else {
            catalog.insert("ViewerPreferences", Object::Dictionary(dict));
        }
        Ok(())
    }
}
