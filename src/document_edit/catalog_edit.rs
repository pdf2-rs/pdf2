//! Catalog and name-tree write helpers.

use crate::action_extended::ExtendedActionStep;
use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, PdfString};
use alloc::vec::Vec;

fn catalog_id(edit: &MutableDocument) -> Result<ObjectId> {
    match edit.base().trailer().get(b"Root") {
        Some(Object::Reference(id)) => Ok(*id),
        _ => Err(Error::malformed("/Root must be an indirect object")),
    }
}

fn catalog_dictionary(edit: &MutableDocument, id: ObjectId) -> Result<Dictionary> {
    edit.get_object(id)?
        .as_dict()
        .cloned()
        .ok_or_else(|| Error::malformed("the catalog is not a dictionary"))
}

impl MutableDocument {
    /// Set or clear the catalog's `/Version` name (§7.7.2, Table 29).
    ///
    /// `version` must be `1.0`–`1.7` or `2.0`; `None` removes the entry. An
    /// invalid name is refused before the catalog changes.
    pub fn set_catalog_version(&mut self, version: Option<&str>) -> Result<()> {
        if let Some(value) = version {
            crate::viewer::validate_catalog_version(value)?;
        }
        let root_id = catalog_id(self)?;
        let mut catalog = catalog_dictionary(self, root_id)?;
        match version {
            Some(value) => {
                catalog.insert("Version", Object::name(value));
            }
            None => {
                catalog.remove(b"Version");
            }
        }
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Remove the catalog's `/Version` entry.
    pub fn clear_catalog_version(&mut self) -> Result<()> {
        self.set_catalog_version(None)
    }

    /// Remove the catalog's `/ViewerPreferences` entry.
    pub fn clear_viewer_preferences(&mut self) -> Result<()> {
        let root_id = catalog_id(self)?;
        let mut catalog = catalog_dictionary(self, root_id)?;
        if catalog.remove(b"ViewerPreferences").is_some() {
            self.set_object(root_id, Object::Dictionary(catalog));
        }
        Ok(())
    }

    /// Remove the catalog's `/Lang` entry.
    pub fn clear_document_language(&mut self) -> Result<()> {
        let root_id = catalog_id(self)?;
        let mut catalog = catalog_dictionary(self, root_id)?;
        if catalog.remove(b"Lang").is_some() {
            self.set_object(root_id, Object::Dictionary(catalog));
        }
        Ok(())
    }

    /// Remove the catalog's `/OpenAction` entry.
    pub fn clear_open_action(&mut self) -> Result<()> {
        let root_id = catalog_id(self)?;
        let mut catalog = catalog_dictionary(self, root_id)?;
        if catalog.remove(b"OpenAction").is_some() {
            self.set_object(root_id, Object::Dictionary(catalog));
        }
        Ok(())
    }

    /// Remove the catalog's `/PageLabels` entry.
    pub fn clear_page_labels(&mut self) -> Result<()> {
        let root_id = catalog_id(self)?;
        let mut catalog = catalog_dictionary(self, root_id)?;
        if catalog.remove(b"PageLabels").is_some() {
            self.set_object(root_id, Object::Dictionary(catalog));
        }
        Ok(())
    }

    /// Replace the catalog's named destinations (§12.3.2).
    ///
    /// Writes a sorted `/Names /Dests` name tree with one flat `/Names` array
    /// and removes any legacy `/Dests` dictionary so old and new entries
    /// cannot mix. Each entry names a page by zero-based index and a view;
    /// an empty slice clears named destinations. Empty or duplicate names,
    /// out-of-range pages, direct pages, non-finite view values and more than
    /// 4096 entries are refused before the overlay changes.
    pub fn set_named_destinations(
        &mut self,
        entries: &[crate::NamedDestinationEntry],
    ) -> Result<()> {
        if entries.is_empty() {
            return self.clear_named_destinations();
        }
        let pages = self.pages()?;
        let page_ids: Vec<Option<ObjectId>> = pages.iter().map(|page| page.id).collect();
        let tree = crate::named_destination_write::named_destinations_tree(entries, &page_ids)?;
        let root_id = catalog_id(self)?;
        let mut catalog = catalog_dictionary(self, root_id)?;
        catalog.remove(b"Dests");
        let mut names = match catalog.get(b"Names") {
            None | Some(Object::Null) => Dictionary::new(),
            Some(value) => match self.resolve(Some(value))? {
                Some(Object::Dictionary(dict)) => dict,
                Some(Object::Null) | None => Dictionary::new(),
                _ => return Err(Error::malformed("the catalog /Names is not a dictionary")),
            },
        };
        names.insert("Dests", Object::Dictionary(tree));
        catalog.insert("Names", Object::Dictionary(names));
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Clear named destinations while preserving unrelated `/Names` trees.
    pub fn clear_named_destinations(&mut self) -> Result<()> {
        let root_id = catalog_id(self)?;
        let mut catalog = catalog_dictionary(self, root_id)?;
        let mut changed = catalog.remove(b"Dests").is_some();
        if let Some(names) = catalog.get(b"Names").cloned() {
            match names {
                Object::Reference(id) => {
                    let mut dict = self
                        .get_object(id)?
                        .as_dict()
                        .cloned()
                        .ok_or_else(|| Error::malformed("/Names is not a dictionary"))?;
                    if dict.remove(b"Dests").is_some() {
                        changed = true;
                        if dict.entries().is_empty() {
                            catalog.remove(b"Names");
                        } else {
                            self.set_object(id, Object::Dictionary(dict));
                        }
                    }
                }
                Object::Dictionary(mut dict) => {
                    if dict.remove(b"Dests").is_some() {
                        changed = true;
                        if dict.entries().is_empty() {
                            catalog.remove(b"Names");
                        } else {
                            catalog.insert("Names", Object::Dictionary(dict));
                        }
                    }
                }
                Object::Null => {}
                _ => return Err(Error::malformed("/Names is not a dictionary")),
            }
        }
        if changed {
            self.set_object(root_id, Object::Dictionary(catalog));
        }
        Ok(())
    }

    /// Set or clear the catalog's `/PageMode` entry (12.2).
    pub fn set_document_page_mode(&mut self, mode: Option<&str>) -> Result<()> {
        if let Some(value) = mode
            && !matches!(
                value,
                "UseNone" | "UseOutlines" | "UseThumbs" | "FullScreen" | "UseOC" | "UseAttachments"
            )
        {
            return Err(Error::malformed("unknown /PageMode value"));
        }
        let root_id = catalog_id(self)?;
        let mut catalog = catalog_dictionary(self, root_id)?;
        match mode {
            Some(value) => {
                catalog.insert("PageMode", Object::name(value));
            }
            None => {
                catalog.remove(b"PageMode");
            }
        }
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Write the supported `/ViewerPreferences` entries, preserving others.
    pub fn set_viewer_preferences(
        &mut self,
        preferences: &crate::viewer::ViewerPreferences,
    ) -> Result<()> {
        let root_id = catalog_id(self)?;
        let mut catalog = catalog_dictionary(self, root_id)?;
        let mut dict = match catalog.get(b"ViewerPreferences") {
            Some(value) => match self.resolve(Some(value))? {
                Some(Object::Dictionary(dict)) => dict,
                _ => Dictionary::new(),
            },
            None => Dictionary::new(),
        };
        crate::viewer::write_into(&mut dict, preferences)?;
        if dict.entries().is_empty() {
            catalog.remove(b"ViewerPreferences");
        } else {
            catalog.insert("ViewerPreferences", Object::Dictionary(dict));
        }
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Write the print-related `/ViewerPreferences` entries (§12.2),
    /// preserving other entries and removing an empty dictionary.
    pub fn set_viewer_print_preferences(
        &mut self,
        preferences: &crate::viewer_print::ViewerPrintPreferences,
    ) -> Result<()> {
        let root_id = catalog_id(self)?;
        let mut catalog = catalog_dictionary(self, root_id)?;
        let mut dict = match catalog.get(b"ViewerPreferences") {
            Some(value) => match self.resolve(Some(value))? {
                Some(Object::Dictionary(dict)) => dict,
                _ => Dictionary::new(),
            },
            None => Dictionary::new(),
        };
        crate::viewer_print::write_into(&mut dict, preferences)?;
        if dict.entries().is_empty() {
            catalog.remove(b"ViewerPreferences");
        } else {
            catalog.insert("ViewerPreferences", Object::Dictionary(dict));
        }
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Set or clear the catalog's `/PageLayout` entry (12.2).
    pub fn set_document_page_layout(&mut self, layout: Option<&str>) -> Result<()> {
        if let Some(value) = layout
            && !matches!(
                value,
                "SinglePage"
                    | "OneColumn"
                    | "TwoColumnLeft"
                    | "TwoColumnRight"
                    | "TwoPageLeft"
                    | "TwoPageRight"
            )
        {
            return Err(Error::malformed("unknown /PageLayout value"));
        }
        let root_id = catalog_id(self)?;
        let mut catalog = catalog_dictionary(self, root_id)?;
        match layout {
            Some(value) => {
                catalog.insert("PageLayout", Object::name(value));
            }
            None => {
                catalog.remove(b"PageLayout");
            }
        }
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Set or clear the catalog's `/MarkInfo /Marked` flag.
    pub fn set_marked(&mut self, marked: bool) -> Result<()> {
        let root_id = catalog_id(self)?;
        let mut catalog = catalog_dictionary(self, root_id)?;
        let mut info = match catalog.get(b"MarkInfo") {
            Some(value) => match self.resolve(Some(value))? {
                Some(Object::Dictionary(dict)) => dict,
                _ => Dictionary::new(),
            },
            None => Dictionary::new(),
        };
        if marked {
            info.insert("Marked", Object::Boolean(true));
        } else {
            info.remove(b"Marked");
        }
        if info.entries().is_empty() {
            catalog.remove(b"MarkInfo");
        } else {
            catalog.insert("MarkInfo", Object::Dictionary(info));
        }
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Remove the catalog's `/Metadata` stream reference.
    pub fn clear_metadata(&mut self) -> Result<()> {
        let root_id = catalog_id(self)?;
        let mut catalog = catalog_dictionary(self, root_id)?;
        catalog.remove(b"Metadata");
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Point the catalog's `/OpenAction` at a URI action.
    pub fn set_open_action_uri(&mut self, uri: &str) -> Result<()> {
        crate::caps::check_text(uri)?;
        let root_id = catalog_id(self)?;
        let mut catalog = catalog_dictionary(self, root_id)?;
        let mut action = Dictionary::new();
        action.insert("S", Object::name("URI"));
        let mut string = PdfString::literal(Vec::new());
        string.set_text_value(uri);
        action.insert("URI", Object::String(string));
        catalog.insert("OpenAction", Object::Dictionary(action));
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Point the catalog's `/OpenAction` at an existing named destination.
    pub fn set_open_action_destination(&mut self, name: &str) -> Result<()> {
        crate::caps::check_text(name)?;
        if !crate::named_destination_write::overlay_has_named_destination(self, name)? {
            return Err(Error::malformed("no named destination with that name"));
        }
        let root_id = catalog_id(self)?;
        let mut catalog = catalog_dictionary(self, root_id)?;
        let mut string = PdfString::literal(Vec::new());
        string.set_text_value(name);
        catalog.insert("OpenAction", Object::String(string));
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Point the catalog's `/OpenAction` at page `index` with a `/Fit` view.
    pub fn set_open_action_page(&mut self, index: usize) -> Result<()> {
        let page = self.page(index)?;
        let page_id = page
            .id
            .ok_or_else(|| Error::malformed("a direct page has no object to open"))?;
        let root_id = catalog_id(self)?;
        let mut catalog = catalog_dictionary(self, root_id)?;
        catalog.insert(
            "OpenAction",
            Object::Array(alloc::vec![Object::Reference(page_id), Object::name("Fit")]),
        );
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Point the catalog's `/OpenAction` at a [`crate::navigate::LinkAction`] (§12.3.2).
    ///
    /// A `GoTo` destination names its page by zero-based index; the page
    /// reference is taken from the current page tree and the read-side
    /// `page_ref` is ignored. `FitRectangle` uses the page's media box, and a
    /// destination without a page or with `Unknown` kind is refused. Any action
    /// other than `/GoTo` or `/URI` is refused as unsupported.
    pub fn set_open_action(&mut self, action: &crate::navigate::LinkAction) -> Result<()> {
        use crate::navigate::{DestinationKind, LinkAction};
        match action {
            LinkAction::Uri(uri) => self.set_open_action_uri(uri),
            LinkAction::Other(_) => Err(Error::Unsupported {
                what: "an /OpenAction action other than /GoTo or /URI",
            }),
            LinkAction::GoTo(destination) => {
                let index = destination
                    .page
                    .ok_or_else(|| Error::malformed("an open action destination needs a page"))?;
                let page = self.page(index)?;
                let page_id = page
                    .id
                    .ok_or_else(|| Error::malformed("a direct page has no object to open"))?;
                let mut items = alloc::vec![Object::Reference(page_id)];
                match destination.kind {
                    DestinationKind::Fit => items.push(Object::name("Fit")),
                    DestinationKind::FitHorizontally => {
                        items.push(Object::name("FitH"));
                        items.push(Object::Null);
                    }
                    DestinationKind::FitVertically => {
                        items.push(Object::name("FitV"));
                        items.push(Object::Null);
                    }
                    DestinationKind::FitRectangle => {
                        let rect = page.media_box.ok_or_else(|| {
                            Error::malformed("a /FitR open action needs a page media box")
                        })?;
                        items.push(Object::name("FitR"));
                        items.extend([
                            Object::Real(rect.x0),
                            Object::Real(rect.y0),
                            Object::Real(rect.x1),
                            Object::Real(rect.y1),
                        ]);
                    }
                    DestinationKind::Xyz => {
                        items.push(Object::name("XYZ"));
                        items.extend([Object::Null, Object::Null, Object::Null]);
                    }
                    DestinationKind::Unknown => {
                        return Err(Error::malformed(
                            "an open action destination needs a known kind",
                        ));
                    }
                }
                let root_id = catalog_id(self)?;
                let mut catalog = catalog_dictionary(self, root_id)?;
                catalog.insert("OpenAction", Object::Array(items));
                self.set_object(root_id, Object::Dictionary(catalog));
                Ok(())
            }
        }
    }

    /// Point the catalog's `/OpenAction` at an [`ActionStep`](crate::ActionStep) chain
    /// (§12.3.2, §12.6.2).
    ///
    /// The action uses the complete [`ActionDetail`](crate::ActionDetail)
    /// model and its optional `/Next` follow-up actions, written as one
    /// dictionary for a single follow-up or an array for several. Validation
    /// happens before the catalog changes: unsupported actions, invalid
    /// destinations, reserved form flags, undeclared optional-content groups,
    /// malformed `/Next` shapes and chains past the depth or entry caps leave
    /// the overlay unchanged.
    pub fn set_open_action_with_next(
        &mut self,
        action: &crate::action_next::ActionStep,
    ) -> Result<()> {
        let value = super::additional_actions_edit::action_step_object_for_edit(self, action)?;
        let root_id = catalog_id(self)?;
        let mut catalog = catalog_dictionary(self, root_id)?;
        catalog.insert("OpenAction", value);
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Point the catalog's `/OpenAction` at an [`ExtendedActionStep`] chain
    /// including `/GoToE` and `/GoToDp` (§12.3.2, §12.6, §12.6.4.4,
    /// §12.6.4.5).
    ///
    /// The action and `/Next` chain are serialized and validated before the
    /// catalog changes, with the same refusals as
    /// [`MutableDocument::set_open_action_with_next`] plus `/GoToE` target and
    /// `/GoToDp` reference validation.
    pub fn set_open_action_extended(&mut self, action: &ExtendedActionStep) -> Result<()> {
        let value =
            super::additional_actions_edit::action_extended_step_object_for_edit(self, action)?;
        let root_id = catalog_id(self)?;
        let mut catalog = catalog_dictionary(self, root_id)?;
        catalog.insert("OpenAction", value);
        self.set_object(root_id, Object::Dictionary(catalog));
        Ok(())
    }

    /// Set or clear the catalog's base URI (`/URI /Base`, §7.7.2,
    /// §12.6.4.8).
    ///
    /// `base` must be a non-empty ASCII URI without control characters and
    /// within the catalog string cap; `None` removes `/Base`. Other `/URI`
    /// entries and catalog keys are preserved, and an empty `/URI` dictionary
    /// is removed. Refusals leave the overlay unchanged.
    pub fn set_document_base_uri(&mut self, base: Option<&str>) -> Result<()> {
        if let Some(value) = base {
            crate::viewer::validate_catalog_base_uri(value)?;
        }
        let root_id = catalog_id(self)?;
        let mut catalog = catalog_dictionary(self, root_id)?;
        let mut uri = match catalog.get(b"URI") {
            Some(value) => match self.resolve(Some(value))? {
                Some(Object::Dictionary(dict)) => dict,
                Some(Object::Null) | None => Dictionary::new(),
                _ => return Err(Error::malformed("the catalog /URI must be a dictionary")),
            },
            None => Dictionary::new(),
        };
        let changed = match base {
            Some(value) => {
                let string = PdfString::literal(value.as_bytes().to_vec());
                uri.insert("Base", Object::String(string));
                true
            }
            None => uri.remove(b"Base").is_some(),
        };
        if changed {
            if uri.entries().is_empty() {
                catalog.remove(b"URI");
            } else {
                catalog.insert("URI", Object::Dictionary(uri));
            }
            self.set_object(root_id, Object::Dictionary(catalog));
        }
        Ok(())
    }

    /// Remove the catalog's `/URI /Base` entry, preserving other entries.
    pub fn clear_document_base_uri(&mut self) -> Result<()> {
        self.set_document_base_uri(None)
    }
}
