//! Catalog `/ViewerPreferences` (§12.2).

use alloc::string::String;
use alloc::vec::Vec;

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
    /// `/PrintPageRange`: zero-based inclusive `(first, last)` page pairs.
    pub print_page_range: Vec<(u32, u32)>,
    /// `/NumCopies`, when present; must be at least 1.
    pub num_copies: Option<u32>,
    /// `/Enforce`: preference keys the document asks viewers to enforce.
    pub enforce: Vec<String>,
}

/// The viewer preference keys `/Enforce` may name (§12.2, Table 150).
pub(crate) const ENFORCE_KEYS: [&str; 13] = [
    "HideToolbar",
    "HideMenubar",
    "HideWindowUI",
    "FitWindow",
    "CenterWindow",
    "DisplayDocTitle",
    "NonFullScreenPageMode",
    "Direction",
    "PrintScaling",
    "Duplex",
    "PickTrayByPDFSize",
    "PrintPageRange",
    "NumCopies",
];

const MAX_VIEWER_RANGE_PAIRS: usize = 4096;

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
    if let Some(copies) = preferences.num_copies {
        if copies == 0 {
            return Err(Error::malformed("/NumCopies must be at least 1"));
        }
        dict.insert("NumCopies", Object::Integer(i64::from(copies)));
    } else {
        dict.remove(b"NumCopies");
    }
    if preferences.print_page_range.is_empty() {
        dict.remove(b"PrintPageRange");
    } else {
        if preferences.print_page_range.len() > MAX_VIEWER_RANGE_PAIRS {
            return Err(Error::TooMany {
                what: "/PrintPageRange pairs",
                limit: MAX_VIEWER_RANGE_PAIRS,
            });
        }
        let mut previous_end: Option<u32> = None;
        let mut items = Vec::with_capacity(preferences.print_page_range.len() * 2);
        for &(first, last) in &preferences.print_page_range {
            if first > last {
                return Err(Error::malformed(
                    "a /PrintPageRange pair must be in ascending order",
                ));
            }
            if let Some(end) = previous_end
                && first <= end
            {
                return Err(Error::malformed(
                    "/PrintPageRange pairs must be in increasing order",
                ));
            }
            previous_end = Some(last);
            items.push(Object::Integer(i64::from(first)));
            items.push(Object::Integer(i64::from(last)));
        }
        dict.insert("PrintPageRange", Object::Array(items));
    }
    if preferences.enforce.is_empty() {
        dict.remove(b"Enforce");
    } else {
        if preferences.enforce.len() > MAX_VIEWER_RANGE_PAIRS {
            return Err(Error::TooMany {
                what: "/Enforce entries",
                limit: MAX_VIEWER_RANGE_PAIRS,
            });
        }
        let mut names: Vec<Object> = Vec::with_capacity(preferences.enforce.len());
        for key in &preferences.enforce {
            if !ENFORCE_KEYS.contains(&key.as_str()) {
                return Err(Error::malformed("unknown /Enforce preference key"));
            }
            if key.len() > MAX_VIEWER_PREFERENCE_NAME_BYTES {
                return Err(Error::TooMany {
                    what: "a viewer preference name",
                    limit: MAX_VIEWER_PREFERENCE_NAME_BYTES,
                });
            }
            if names.iter().any(|existing| {
                matches!(existing, Object::Name(name) if name.as_slice() == key.as_bytes())
            }) {
                return Err(Error::malformed("duplicate /Enforce preference key"));
            }
            names.push(Object::name(key.as_str()));
        }
        dict.insert("Enforce", Object::Array(names));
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
        match self.resolve(Some(&value))? {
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
        match self.resolve(Some(&value))? {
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
                self.resolve(Some(value))?,
                Some(Object::Boolean(true))
            ))
        };
        let resolve_integer = |value: &Object| -> Result<Option<i64>> {
            match self.resolve(Some(value))? {
                Some(Object::Integer(number)) => Ok(Some(number)),
                Some(Object::Null) | None => Ok(None),
                _ => Err(Error::malformed("viewer preference must be an integer")),
            }
        };
        let print_page_range = || -> Result<Vec<(u32, u32)>> {
            let Some(value) = dict.get(b"PrintPageRange") else {
                return Ok(Vec::new());
            };
            let items = match self.resolve(Some(value))? {
                Some(Object::Array(items)) => items,
                Some(Object::Null) | None => return Ok(Vec::new()),
                _ => return Err(Error::malformed("/PrintPageRange must be an array")),
            };
            if !items.len().is_multiple_of(2) {
                return Err(Error::malformed(
                    "/PrintPageRange must have an even number of integers",
                ));
            }
            let pairs = items.len() / 2;
            if pairs > MAX_VIEWER_RANGE_PAIRS {
                return Err(Error::TooMany {
                    what: "/PrintPageRange pairs",
                    limit: MAX_VIEWER_RANGE_PAIRS,
                });
            }
            let mut out = Vec::with_capacity(pairs);
            let mut previous_end: Option<u32> = None;
            for pair in items.chunks(2) {
                let first = resolve_integer(&pair[0])?;
                let last = resolve_integer(&pair[1])?;
                let (Some(first), Some(last)) = (first, last) else {
                    return Err(Error::malformed("/PrintPageRange entries must be integers"));
                };
                let first = u32::try_from(first).map_err(|_| {
                    Error::malformed("/PrintPageRange page numbers must be non-negative")
                })?;
                let last = u32::try_from(last).map_err(|_| {
                    Error::malformed("/PrintPageRange page numbers must be non-negative")
                })?;
                if first > last {
                    return Err(Error::malformed(
                        "/PrintPageRange pair must be in ascending order",
                    ));
                }
                if let Some(end) = previous_end
                    && first <= end
                {
                    return Err(Error::malformed(
                        "/PrintPageRange pairs must be in increasing order",
                    ));
                }
                previous_end = Some(last);
                out.push((first, last));
            }
            Ok(out)
        };
        let num_copies = || -> Result<Option<u32>> {
            let Some(value) = dict.get(b"NumCopies") else {
                return Ok(None);
            };
            let number = resolve_integer(value)?
                .ok_or_else(|| Error::malformed("/NumCopies must be an integer"))?;
            if number < 1 {
                return Err(Error::malformed("/NumCopies must be at least 1"));
            }
            let copies = u32::try_from(number)
                .map_err(|_| Error::malformed("/NumCopies is out of range"))?;
            Ok(Some(copies))
        };
        let enforce = || -> Result<Vec<String>> {
            let Some(value) = dict.get(b"Enforce") else {
                return Ok(Vec::new());
            };
            let items = match self.resolve(Some(value))? {
                Some(Object::Array(items)) => items,
                Some(Object::Null) | None => return Ok(Vec::new()),
                _ => return Err(Error::malformed("/Enforce must be an array")),
            };
            if items.len() > MAX_VIEWER_RANGE_PAIRS {
                return Err(Error::TooMany {
                    what: "/Enforce entries",
                    limit: MAX_VIEWER_RANGE_PAIRS,
                });
            }
            let mut out = Vec::with_capacity(items.len());
            for item in &items {
                match self.resolve(Some(item))? {
                    Some(Object::Name(name)) => {
                        if name.len() > MAX_VIEWER_PREFERENCE_NAME_BYTES {
                            return Err(Error::TooMany {
                                what: "a viewer preference name",
                                limit: MAX_VIEWER_PREFERENCE_NAME_BYTES,
                            });
                        }
                        out.push(String::from_utf8_lossy(&name).into_owned());
                    }
                    _ => return Err(Error::malformed("/Enforce entries must be names")),
                }
            }
            Ok(out)
        };
        let name = |key: &[u8]| -> Result<Option<String>> {
            let Some(value) = dict.get(key) else {
                return Ok(None);
            };
            let value = match self.resolve(Some(value))? {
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
            print_page_range: print_page_range()?,
            num_copies: num_copies()?,
            enforce: enforce()?,
        }))
    }
}

#[cfg(test)]
mod tests;
