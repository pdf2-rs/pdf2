//! Catalog `/ViewerPreferences` (§12.2).

use alloc::string::String;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;

/// The document's viewer preferences, read from the catalog's
/// `/ViewerPreferences` dictionary (§12.2).
///
/// Boolean entries default to `false` when absent; name-valued entries are
/// kept as written so a caller can present or ignore values added by later
/// PDF versions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ViewerPreferences {
    /// `/HideToolbar`
    pub hide_toolbar: bool,
    /// `/HideMenubar`
    pub hide_menubar: bool,
    /// `/HideWindowUI`
    pub hide_window_ui: bool,
    /// `/FitWindow`
    pub fit_window: bool,
    /// `/CenterWindow`
    pub center_window: bool,
    /// `/DisplayDocTitle`
    pub display_doc_title: bool,
    /// `/Direction /R2L` (right-to-left reading order); `/R` is accepted as a legacy spelling.
    pub direction_right_to_left: bool,
    /// `/PrintScaling /None`; `true` only for `/None`.
    pub print_scaling_none: bool,
    /// `/NonFullScreenPageMode`, e.g. `UseOutlines`, `UseThumbs`, `UseOC`.
    pub non_full_screen_page_mode: Option<String>,
    /// `/Duplex`, e.g. `Simplex`, `DuplexFlipShortEdge`, `DuplexFlipLongEdge`.
    pub duplex: Option<String>,
    /// `/PickTrayByPDFSize`
    pub pick_tray_by_pdf_size: bool,
}

impl Document {
    /// Read a string-valued catalog entry, resolving indirect references.
    fn catalog_string(&self, key: &[u8]) -> Result<Option<String>> {
        let root = match self.trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => return Err(Error::malformed("/Root must be an indirect object")),
        };
        let value = self.with_object(root, |object| {
            Ok(object.as_dict().and_then(|dict| dict.get(key).cloned()))
        })?;
        let Some(value) = value else {
            return Ok(None);
        };
        match self.resolve(Some(&value))? {
            Some(Object::String(text)) => Ok(Some(text.text_value())),
            Some(Object::Null) | None => Ok(None),
            _ => Err(Error::malformed("catalog entry must be a string")),
        }
    }

    /// Read a name-valued catalog entry, resolving indirect references.
    fn catalog_name(&self, key: &[u8]) -> Result<Option<String>> {
        let root = match self.trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => return Err(Error::malformed("/Root must be an indirect object")),
        };
        let value = self.with_object(root, |object| {
            Ok(object.as_dict().and_then(|dict| dict.get(key).cloned()))
        })?;
        let Some(value) = value else {
            return Ok(None);
        };
        match self.resolve(Some(&value))? {
            Some(Object::Name(name)) => Ok(Some(String::from_utf8_lossy(&name).into_owned())),
            Some(Object::Null) | None => Ok(None),
            _ => Err(Error::malformed("catalog entry must be a name")),
        }
    }

    /// Read the catalog's `/PageMode` name, or `None` when absent.
    pub fn document_page_mode(&self) -> Result<Option<String>> {
        self.catalog_name(b"PageMode")
    }

    /// Read the catalog's `/PageLayout` name, or `None` when absent.
    pub fn document_page_layout(&self) -> Result<Option<String>> {
        self.catalog_name(b"PageLayout")
    }

    /// Read the catalog's `/Lang` string, or `None` when absent.
    pub fn document_language(&self) -> Result<Option<String>> {
        self.catalog_string(b"Lang")
    }

    /// Read the catalog's `/ViewerPreferences` dictionary (§12.2).
    ///
    /// Returns `None` when the catalog has no `/ViewerPreferences` entry and
    /// refuses a `/ViewerPreferences` value that is not a dictionary.
    pub fn viewer_preferences(&self) -> Result<Option<ViewerPreferences>> {
        let root = match self.trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => return Err(Error::malformed("/Root must be an indirect object")),
        };
        let Some(value) = self.with_object(root, |object| {
            Ok(object
                .as_dict()
                .and_then(|dict| dict.get(b"ViewerPreferences").cloned()))
        })?
        else {
            return Ok(None);
        };
        let dict = match value {
            Object::Dictionary(dict) => dict,
            Object::Reference(_) => match self.resolve(Some(&value))? {
                Some(Object::Dictionary(dict)) => dict,
                _ => return Err(Error::malformed("/ViewerPreferences must be a dictionary")),
            },
            _ => return Err(Error::malformed("/ViewerPreferences must be a dictionary")),
        };
        if dict.entries().len() > 4096 {
            return Err(Error::TooMany {
                what: "/ViewerPreferences entries",
                limit: 4096,
            });
        }
        let flag = |key: &[u8]| -> Result<bool> {
            let Some(value) = dict.get(key) else {
                return Ok(false);
            };
            Ok(matches!(
                self.resolve(Some(value))?,
                Some(Object::Boolean(true))
            ))
        };
        let name = |key: &[u8]| -> Result<Option<String>> {
            let Some(value) = dict.get(key) else {
                return Ok(None);
            };
            Ok(match self.resolve(Some(value))? {
                Some(Object::Name(name)) => Some(String::from_utf8_lossy(&name).into_owned()),
                Some(Object::String(string)) => Some(string.text_value()),
                _ => None,
            })
        };
        Ok(Some(ViewerPreferences {
            hide_toolbar: flag(b"HideToolbar")?,
            hide_menubar: flag(b"HideMenubar")?,
            hide_window_ui: flag(b"HideWindowUI")?,
            fit_window: flag(b"FitWindow")?,
            center_window: flag(b"CenterWindow")?,
            display_doc_title: flag(b"DisplayDocTitle")?,
            direction_right_to_left: matches!(
                name(b"Direction")?.as_deref(),
                Some("R2L") | Some("R")
            ),
            print_scaling_none: name(b"PrintScaling")?.as_deref() == Some("None"),
            non_full_screen_page_mode: name(b"NonFullScreenPageMode")?,
            duplex: name(b"Duplex")?,
            pick_tray_by_pdf_size: flag(b"PickTrayByPDFSize")?,
        }))
    }
}
