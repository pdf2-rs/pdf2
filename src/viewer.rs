//! Catalog `/ViewerPreferences` (§12.2).

use alloc::string::String;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

const MAX_CATALOG_VALUE_BYTES: usize = 4096;
const MAX_VIEWER_PREFERENCE_NAME_BYTES: usize = 4096;

/// The document's viewer preferences, read from the catalog's
/// `/ViewerPreferences` dictionary (§12.2).
///
/// Boolean entries default to `false` when absent; name-valued entries are
/// kept as written so a caller can present or ignore values added by later
/// Validate a catalog `/Version` name (§7.7.2, Table 29): `1.0`–`1.7` or `2.0`.
pub(crate) fn validate_catalog_version(version: &str) -> Result<()> {
    let valid = match version.split_once('.') {
        Some(("1", minor)) => minor.len() == 1 && matches!(minor.as_bytes()[0], b'0'..=b'7'),
        Some(("2", "0")) => true,
        _ => false,
    };
    if !valid {
        return Err(Error::malformed(
            "catalog /Version must be 1.0 to 1.7 or 2.0",
        ));
    }
    Ok(())
}

/// Validate the catalog base URI (`/URI /Base`, §7.7.2, §12.6.4.8): a
/// non-empty ASCII URI string without control characters, within the catalog
/// string cap.
pub(crate) fn validate_catalog_base_uri(uri: &str) -> Result<()> {
    if uri.len() > MAX_CATALOG_VALUE_BYTES {
        return Err(Error::TooMany {
            what: "a catalog string",
            limit: MAX_CATALOG_VALUE_BYTES,
        });
    }
    if !uri.is_ascii() {
        return Err(Error::malformed(
            "the catalog /URI /Base must be an ASCII string",
        ));
    }
    if uri.is_empty() {
        return Err(Error::malformed("the catalog /URI /Base must not be empty"));
    }
    if uri.chars().any(char::is_control) {
        return Err(Error::malformed(
            "the catalog /URI /Base must not contain control characters",
        ));
    }
    Ok(())
}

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

/// Write the modeled `/ViewerPreferences` entries into `dict`, omitting false
/// flags and absent or empty name modes. Shared by the incremental editor and
/// the new-document writer.
pub(crate) fn write_into(dict: &mut Dictionary, preferences: &ViewerPreferences) -> Result<()> {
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
    Ok(())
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
        match self.resolve_shallow(Some(&value))? {
            Some(Object::String(text)) => {
                if text.as_bytes().len() > MAX_CATALOG_VALUE_BYTES * 2 + 2 {
                    return Err(Error::TooMany {
                        what: "a catalog string",
                        limit: MAX_CATALOG_VALUE_BYTES,
                    });
                }
                let value = text.text_value();
                if value.len() > MAX_CATALOG_VALUE_BYTES {
                    return Err(Error::TooMany {
                        what: "a catalog string",
                        limit: MAX_CATALOG_VALUE_BYTES,
                    });
                }
                Ok(Some(value))
            }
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
        match self.resolve_shallow(Some(&value))? {
            Some(Object::Name(name)) => {
                if name.len() > MAX_CATALOG_VALUE_BYTES {
                    return Err(Error::TooMany {
                        what: "a catalog name",
                        limit: MAX_CATALOG_VALUE_BYTES,
                    });
                }
                Ok(Some(String::from_utf8_lossy(&name).into_owned()))
            }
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

    /// Read the catalog's `/Version` name, or `None` when absent.
    pub fn document_catalog_version(&self) -> Result<Option<String>> {
        self.catalog_name(b"Version")
    }

    /// Read the catalog's base URI (`/URI /Base`, §7.7.2 Table 29,
    /// §12.6.4.8), or `None` when absent.
    ///
    /// A null `/URI` or `/Base` reads as absent. A `/URI` that is not a
    /// dictionary, a `/Base` that is not a string, an overlong, empty or
    /// non-ASCII string, or a control character is refused.
    pub fn document_base_uri(&self) -> Result<Option<String>> {
        let root = match self.trailer().get(b"Root") {
            Some(Object::Reference(id)) => *id,
            _ => return Err(Error::malformed("/Root must be an indirect object")),
        };
        let Some(uri_value) = self.with_object(root, |object| {
            Ok(object.as_dict().and_then(|dict| dict.get(b"URI").cloned()))
        })?
        else {
            return Ok(None);
        };
        let uri = match self.resolve_shallow(Some(&uri_value))? {
            None | Some(Object::Null) => return Ok(None),
            Some(Object::Dictionary(dict)) => dict,
            Some(_) => return Err(Error::malformed("the catalog /URI must be a dictionary")),
        };
        if uri.entries().len() > 4096 {
            return Err(Error::TooMany {
                what: "/URI entries",
                limit: 4096,
            });
        }
        let Some(base_value) = uri.get(b"Base") else {
            return Ok(None);
        };
        match self.resolve_shallow(Some(base_value))? {
            None | Some(Object::Null) => Ok(None),
            Some(Object::String(text)) => {
                let bytes = text.as_bytes();
                if bytes.len() > MAX_CATALOG_VALUE_BYTES {
                    return Err(Error::TooMany {
                        what: "a catalog string",
                        limit: MAX_CATALOG_VALUE_BYTES,
                    });
                }
                if !bytes.is_ascii() {
                    return Err(Error::malformed(
                        "the catalog /URI /Base must be an ASCII string",
                    ));
                }
                let value = String::from_utf8_lossy(bytes).into_owned();
                validate_catalog_base_uri(&value)?;
                Ok(Some(value))
            }
            Some(_) => Err(Error::malformed("the catalog /URI /Base must be a string")),
        }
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
            Object::Null => return Ok(None),
            Object::Reference(_) => match self.resolve(Some(&value))? {
                Some(Object::Dictionary(dict)) => dict,
                Some(Object::Null) | None => return Ok(None),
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
                self.resolve_shallow(Some(value))?,
                Some(Object::Boolean(true))
            ))
        };
        let name = |key: &[u8]| -> Result<Option<String>> {
            let Some(value) = dict.get(key) else {
                return Ok(None);
            };
            let value = match self.resolve_shallow(Some(value))? {
                Some(Object::Name(name)) => {
                    if name.len() > MAX_CATALOG_VALUE_BYTES {
                        return Err(Error::TooMany {
                            what: "a viewer preference name",
                            limit: MAX_CATALOG_VALUE_BYTES,
                        });
                    }
                    Some(String::from_utf8_lossy(&name).into_owned())
                }
                Some(Object::String(string)) => {
                    if string.as_bytes().len() > MAX_CATALOG_VALUE_BYTES * 2 + 2 {
                        return Err(Error::TooMany {
                            what: "a viewer preference string",
                            limit: MAX_CATALOG_VALUE_BYTES,
                        });
                    }
                    let text = string.text_value();
                    if text.len() > MAX_CATALOG_VALUE_BYTES {
                        return Err(Error::TooMany {
                            what: "a viewer preference string",
                            limit: MAX_CATALOG_VALUE_BYTES,
                        });
                    }
                    Some(text)
                }
                Some(Object::Null) | None => None,
                _ => return Err(Error::malformed("viewer preference must be name or string")),
            };
            Ok(value)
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

impl Document {
    /// Read the print-related viewer preferences (§12.2, Table 150):
    /// `/PrintPageRange`, `/NumCopies` and `/Enforce`.
    ///
    /// Returns `None` when the catalog has no `/ViewerPreferences` entry; a
    /// non-dictionary value or malformed entry is refused.
    pub fn viewer_print_preferences(
        &self,
    ) -> Result<Option<crate::viewer_print::ViewerPrintPreferences>> {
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
            Object::Null => return Ok(None),
            Object::Reference(_) => match self.resolve(Some(&value))? {
                Some(Object::Dictionary(dict)) => dict,
                Some(Object::Null) | None => return Ok(None),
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
        Ok(Some(crate::viewer_print::read_from(&dict, self)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(lang: &str) -> Document {
        let objects = [
            format!("<< /Type /Catalog /Pages 2 0 R /Lang ({lang}) >>"),
            "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
        ];
        let mut out = b"%PDF-2.0\n".to_vec();
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
        }
        let xref = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
        out.extend_from_slice(b"0000000000 65535 f \n");
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objects.len() + 1
            )
            .as_bytes(),
        );
        Document::open(out).expect("opens")
    }

    #[test]
    fn oversized_catalog_string_is_refused() {
        let document = document(&"x".repeat(MAX_CATALOG_VALUE_BYTES + 1));
        assert!(matches!(
            document.document_language(),
            Err(Error::TooMany { limit: 4096, .. })
        ));
    }

    #[test]
    fn oversized_viewer_preference_name_is_refused() {
        let name = "A".repeat(MAX_CATALOG_VALUE_BYTES + 1);
        let objects = [
            format!("<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << /Duplex /{name} >> >>"),
            "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
        ];
        let mut out = b"%PDF-2.0\n".to_vec();
        let mut offsets = Vec::new();
        for (index, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
        }
        let xref = out.len();
        out.extend_from_slice(
            format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes(),
        );
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objects.len() + 1
            )
            .as_bytes(),
        );
        let document = Document::open(out).expect("opens");
        assert!(matches!(
            document.viewer_preferences(),
            Err(Error::TooMany { limit: 4096, .. })
        ));
    }
}
