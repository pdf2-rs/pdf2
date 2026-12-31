//! Portfolio collection split dictionary `/Split` (§12.3.5, Table 158).

use alloc::string::String;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

const MAX_ENTRIES: usize = 4096;

/// The collection split dictionary a viewer uses to split its presentation
/// (§12.3.5, Table 158).
///
/// `/Direction` defaults to `N` (do not split) and `/Position` to `0` when
/// absent; absent entries are stored as `None`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CollectionSplit {
    /// `/Direction`: `H` split horizontally, `V` split vertically or `N` do
    /// not split.
    pub direction: Option<String>,
    /// `/Position`: split position as a percentage from the left or top of
    /// the page, in `0..=100`.
    pub position: Option<f64>,
}

/// Validate a split direction; `H`, `V` and `N` are the only values Table 158
/// defines.
pub(crate) fn validate_direction(direction: &str) -> Result<()> {
    if !matches!(direction, "H" | "V" | "N") {
        return Err(Error::malformed(
            "a collection split /Direction must be H, V or N",
        ));
    }
    Ok(())
}

/// Validate a split position percentage.
pub(crate) fn validate_position(position: f64) -> Result<()> {
    if !position.is_finite() || !(0.0..=100.0).contains(&position) {
        return Err(Error::malformed(
            "a collection split /Position must be finite and in 0..=100",
        ));
    }
    Ok(())
}

fn read_direction(document: &Document, dict: &Dictionary) -> Result<Option<String>> {
    let Some(value) = dict.get(b"Direction") else {
        return Ok(None);
    };
    match document.resolve_shallow(Some(value))? {
        None | Some(Object::Null) => Ok(None),
        Some(Object::Name(name)) => match name.as_slice() {
            b"H" => Ok(Some(String::from("H"))),
            b"V" => Ok(Some(String::from("V"))),
            b"N" => Ok(Some(String::from("N"))),
            _ => Err(Error::malformed(
                "a collection split /Direction must be H, V or N",
            )),
        },
        _ => Err(Error::malformed(
            "a collection split /Direction must be a name",
        )),
    }
}

fn read_position(document: &Document, dict: &Dictionary) -> Result<Option<f64>> {
    let Some(value) = dict.get(b"Position") else {
        return Ok(None);
    };
    let position = match document.resolve_shallow(Some(value))? {
        None | Some(Object::Null) => return Ok(None),
        Some(Object::Integer(number)) => number as f64,
        Some(Object::Real(number)) => number,
        _ => {
            return Err(Error::malformed(
                "a collection split /Position must be a number",
            ));
        }
    };
    validate_position(position)?;
    Ok(Some(position))
}

impl Document {
    /// Read the catalog's `/Collection /Split` dictionary (§12.3.5,
    /// Table 158).
    ///
    /// Returns `None` when the catalog has no `/Collection`, the collection
    /// has no `/Split`, or `/Split` is `null`. `/Direction` must be `H`, `V`
    /// or `N` and `/Position` a finite number in `0..=100`; a `/Type` other
    /// than `/CollectionSplit`, a non-dictionary `/Split` and more than 4096
    /// entries are refused.
    pub fn collection_split(&self) -> Result<Option<CollectionSplit>> {
        let catalog = self.catalog_dict()?;
        let Some(collection_value) = catalog.get(b"Collection") else {
            return Ok(None);
        };
        let collection = match self.resolve_shallow(Some(collection_value))? {
            None | Some(Object::Null) => return Ok(None),
            Some(Object::Dictionary(dict)) => dict,
            _ => return Err(Error::malformed("/Collection must be a dictionary")),
        };
        let Some(split_value) = collection.get(b"Split") else {
            return Ok(None);
        };
        let split = match self.resolve_shallow(Some(split_value))? {
            None | Some(Object::Null) => return Ok(None),
            Some(Object::Dictionary(dict)) => dict,
            _ => return Err(Error::malformed("/Collection /Split must be a dictionary")),
        };
        if split.entries().len() > MAX_ENTRIES {
            return Err(Error::TooMany {
                what: "/Collection /Split entries",
                limit: MAX_ENTRIES,
            });
        }
        if let Some(value) = split.get(b"Type") {
            match self.resolve_shallow(Some(value))? {
                None | Some(Object::Null) => {}
                Some(Object::Name(name)) if name.as_slice() == b"CollectionSplit" => {}
                _ => {
                    return Err(Error::malformed(
                        "/Collection /Split /Type must be /CollectionSplit",
                    ));
                }
            }
        }
        Ok(Some(CollectionSplit {
            direction: read_direction(self, &split)?,
            position: read_position(self, &split)?,
        }))
    }
}
