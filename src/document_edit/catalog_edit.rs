//! Catalog and name-tree write helpers.

use crate::document::ObjectSource;
use crate::edit::MutableDocument;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object, ObjectId, PdfString};
use alloc::vec::Vec;

const MAX_VIEWER_PREFERENCE_NAME_BYTES: usize = 4096;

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

fn viewer_name(value: Option<&str>) -> Result<Option<Object>> {
    match value {
        None => Ok(None),
        Some("") => Err(Error::malformed(
            "a viewer preference name must not be empty",
        )),
        Some(value) if value.len() > MAX_VIEWER_PREFERENCE_NAME_BYTES => Err(Error::TooMany {
            what: "a viewer preference name",
            limit: MAX_VIEWER_PREFERENCE_NAME_BYTES,
        }),
        Some(value) => Ok(Some(Object::name(value))),
    }
}

impl MutableDocument {
    /// Remove a named entry from `/Names /EmbeddedFiles` and return an error
    /// when no such attachment exists.
    pub fn remove_attachment(&mut self, name: &str) -> Result<()> {
        if name.is_empty() {
            return Err(Error::malformed("an attachment name must not be empty"));
        }
        let root_id = catalog_id(self)?;
        let catalog = catalog_dictionary(self, root_id)?;
        let Some(names_value) = catalog.get(b"Names").cloned() else {
            return Err(Error::malformed("the document has no /Names dictionary"));
        };
        let Some(Object::Dictionary(mut names)) = self.resolve(Some(&names_value))? else {
            return Err(Error::malformed("the catalog /Names is not a dictionary"));
        };
        let mut entries = Vec::new();
        if let Some(tree) = names.get(b"EmbeddedFiles") {
            self.collect_embedded(tree, &mut entries, 0)?;
        }
        let before = entries.len();
        entries.retain(|(existing, _)| existing != name);
        if entries.len() == before {
            return Err(Error::malformed("no attachment with that name"));
        }
        let mut pairs = Vec::with_capacity(entries.len() * 2);
        for (key, id) in entries {
            let mut text = PdfString::literal(Vec::new());
            text.set_text_value(&key);
            pairs.push(Object::String(text));
            pairs.push(Object::Reference(id));
        }
        if pairs.is_empty() {
            names.remove(b"EmbeddedFiles");
        } else {
            let mut tree = Dictionary::new();
            tree.insert("Names", Object::Array(pairs));
            names.insert("EmbeddedFiles", Object::Dictionary(tree));
        }
        crate::edit::catalog_names_update(self, root_id, names)?;
        Ok(())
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
        let flags = [
            ("HideToolbar", preferences.hide_toolbar),
            ("HideMenubar", preferences.hide_menubar),
            ("HideWindowUI", preferences.hide_window_ui),
            ("FitWindow", preferences.fit_window),
            ("CenterWindow", preferences.center_window),
            ("DisplayDocTitle", preferences.display_doc_title),
            ("PickTrayByPDFSize", preferences.pick_tray_by_pdf_size),
        ];
        for (key, value) in flags {
            if value {
                dict.insert(key, Object::Boolean(true));
            } else {
                dict.remove(key.as_bytes());
            }
        }
        match viewer_name(preferences.non_full_screen_page_mode.as_deref())? {
            Some(value) => dict.insert("NonFullScreenPageMode", value),
            None => dict.remove(b"NonFullScreenPageMode"),
        };
        match viewer_name(preferences.duplex.as_deref())? {
            Some(value) => dict.insert("Duplex", value),
            None => dict.remove(b"Duplex"),
        };
        if preferences.direction_right_to_left {
            dict.insert("Direction", Object::name("R2L"));
        } else {
            dict.remove(b"Direction");
        }
        if preferences.print_scaling_none {
            dict.insert("PrintScaling", Object::name("None"));
        } else {
            dict.remove(b"PrintScaling");
        }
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
        if self.base().named_destination(name)?.is_none() {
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
}
