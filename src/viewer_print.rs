//! Viewer print preferences (§12.2, Table 150): `/PrintPageRange`,
//! `/NumCopies` and `/Enforce`.

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

/// The print-related viewer preferences read from the catalog's
/// `/ViewerPreferences` dictionary (§12.2).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ViewerPrintPreferences {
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

const MAX_VIEWER_PREFERENCE_NAME_BYTES: usize = 4096;
const MAX_VIEWER_RANGE_PAIRS: usize = 4096;

/// Write the modeled print entries into `dict`, omitting empty/absent values
/// and rejecting invalid page ranges, copy counts and enforce keys.
pub(crate) fn write_into(
    dict: &mut Dictionary,
    preferences: &ViewerPrintPreferences,
) -> Result<()> {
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

/// Read the print entries from a resolved `/ViewerPreferences` dictionary.
pub(crate) fn read_from(dict: &Dictionary, document: &Document) -> Result<ViewerPrintPreferences> {
    let resolve_integer = |value: &Object| -> Result<Option<i64>> {
        match document.resolve_shallow(Some(value))? {
            Some(Object::Integer(number)) => Ok(Some(number)),
            Some(Object::Null) | None => Ok(None),
            _ => Err(Error::malformed("viewer preference must be an integer")),
        }
    };
    let print_page_range = || -> Result<Vec<(u32, u32)>> {
        let Some(value) = dict.get(b"PrintPageRange") else {
            return Ok(Vec::new());
        };
        if let Object::Array(items) = value
            && items.len() > MAX_VIEWER_RANGE_PAIRS * 2
        {
            return Err(Error::TooMany {
                what: "/PrintPageRange pairs",
                limit: MAX_VIEWER_RANGE_PAIRS,
            });
        }
        let owned;
        let items: &[Object] = match value {
            Object::Array(items) => items.as_slice(),
            Object::Reference(_) => match document.resolve(Some(value))? {
                Some(Object::Array(items)) => {
                    owned = items;
                    owned.as_slice()
                }
                Some(Object::Null) | None => return Ok(Vec::new()),
                _ => return Err(Error::malformed("/PrintPageRange must be an array")),
            },
            Object::Null => return Ok(Vec::new()),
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
        let copies =
            u32::try_from(number).map_err(|_| Error::malformed("/NumCopies is out of range"))?;
        Ok(Some(copies))
    };
    let enforce = || -> Result<Vec<String>> {
        let Some(value) = dict.get(b"Enforce") else {
            return Ok(Vec::new());
        };
        if let Object::Array(items) = value
            && items.len() > MAX_VIEWER_RANGE_PAIRS
        {
            return Err(Error::TooMany {
                what: "/Enforce entries",
                limit: MAX_VIEWER_RANGE_PAIRS,
            });
        }
        let owned;
        let items: &[Object] = match value {
            Object::Array(items) => items.as_slice(),
            Object::Reference(_) => match document.resolve(Some(value))? {
                Some(Object::Array(items)) => {
                    owned = items;
                    owned.as_slice()
                }
                Some(Object::Null) | None => return Ok(Vec::new()),
                _ => return Err(Error::malformed("/Enforce must be an array")),
            },
            Object::Null => return Ok(Vec::new()),
            _ => return Err(Error::malformed("/Enforce must be an array")),
        };
        if items.len() > MAX_VIEWER_RANGE_PAIRS {
            return Err(Error::TooMany {
                what: "/Enforce entries",
                limit: MAX_VIEWER_RANGE_PAIRS,
            });
        }
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            match document.resolve_shallow(Some(item))? {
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
    Ok(ViewerPrintPreferences {
        print_page_range: print_page_range()?,
        num_copies: num_copies()?,
        enforce: enforce()?,
    })
}
