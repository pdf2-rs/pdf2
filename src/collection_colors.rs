//! Portfolio collection colors dictionary `/Colors` (§12.3.5, Table 157).

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

const MAX_ENTRIES: usize = 4096;

/// The colors a viewer uses to present a portfolio collection (§12.3.5,
/// Table 157).
///
/// Each field is an optional DeviceRGB color: three finite components in
/// `0..=1`. Absent entries read as `None`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CollectionColors {
    /// `/Background`: the page background color.
    pub background: Option<[f64; 3]>,
    /// `/CardBackground`: the background of a file card.
    pub card_background: Option<[f64; 3]>,
    /// `/CardBorder`: the border of a file card.
    pub card_border: Option<[f64; 3]>,
    /// `/PrimaryText`: the primary text color.
    pub primary_text: Option<[f64; 3]>,
    /// `/SecondaryText`: the secondary text color.
    pub secondary_text: Option<[f64; 3]>,
}

/// Refuse a color with a non-finite or out-of-range component.
pub(crate) fn validate_color(color: [f64; 3]) -> Result<()> {
    for component in color {
        if !component.is_finite() || !(0.0..=1.0).contains(&component) {
            return Err(Error::malformed(
                "a collection color component must be finite and in 0..=1",
            ));
        }
    }
    Ok(())
}

fn read_color(document: &Document, dict: &Dictionary, key: &[u8]) -> Result<Option<[f64; 3]>> {
    let Some(value) = dict.get(key) else {
        return Ok(None);
    };
    if let Object::Array(items) = value
        && items.len() != 3
    {
        return Err(Error::malformed(
            "a collection /Colors color must hold three numbers",
        ));
    }
    let resolved = document.resolve_shallow(Some(value))?;
    let Some(Object::Array(items)) = resolved else {
        return match resolved {
            None | Some(Object::Null) => Ok(None),
            _ => Err(Error::malformed(
                "a collection /Colors entry must be an array",
            )),
        };
    };
    if items.len() != 3 {
        return Err(Error::malformed(
            "a collection /Colors color must hold three numbers",
        ));
    }
    let mut color = [0.0; 3];
    for (slot, item) in color.iter_mut().zip(&items) {
        let resolved = document.resolve_shallow(Some(item))?;
        let component = resolved
            .as_ref()
            .and_then(Object::as_real)
            .ok_or_else(|| Error::malformed("a collection /Colors color entry must be a number"))?;
        if !component.is_finite() || !(0.0..=1.0).contains(&component) {
            return Err(Error::malformed(
                "a collection color component must be finite and in 0..=1",
            ));
        }
        *slot = component;
    }
    Ok(Some(color))
}

impl Document {
    /// Read the catalog's `/Collection /Colors` dictionary (§12.3.5,
    /// Table 157).
    ///
    /// Returns `None` when the catalog has no `/Collection`, the collection
    /// has no `/Colors`, or `/Colors` is `null`. Each color entry must be an
    /// array of exactly three finite numbers in `0..=1`; a `/Type` other than
    /// `/CollectionColors`, a non-dictionary `/Colors` and more than 4096
    /// entries are refused.
    pub fn collection_colors(&self) -> Result<Option<CollectionColors>> {
        let catalog = self.catalog_dict()?;
        let Some(collection_value) = catalog.get(b"Collection") else {
            return Ok(None);
        };
        let collection = match self.resolve_shallow(Some(collection_value))? {
            None | Some(Object::Null) => return Ok(None),
            Some(Object::Dictionary(dict)) => dict,
            _ => return Err(Error::malformed("/Collection must be a dictionary")),
        };
        let Some(colors_value) = collection.get(b"Colors") else {
            return Ok(None);
        };
        let colors = match self.resolve_shallow(Some(colors_value))? {
            None | Some(Object::Null) => return Ok(None),
            Some(Object::Dictionary(dict)) => dict,
            _ => return Err(Error::malformed("/Collection /Colors must be a dictionary")),
        };
        if colors.entries().len() > MAX_ENTRIES {
            return Err(Error::TooMany {
                what: "/Collection /Colors entries",
                limit: MAX_ENTRIES,
            });
        }
        if let Some(value) = colors.get(b"Type") {
            match self.resolve_shallow(Some(value))? {
                None | Some(Object::Null) => {}
                Some(Object::Name(name)) if name.as_slice() == b"CollectionColors" => {}
                _ => {
                    return Err(Error::malformed(
                        "/Collection /Colors /Type must be /CollectionColors",
                    ));
                }
            }
        }
        Ok(Some(CollectionColors {
            background: read_color(self, &colors, b"Background")?,
            card_background: read_color(self, &colors, b"CardBackground")?,
            card_border: read_color(self, &colors, b"CardBorder")?,
            primary_text: read_color(self, &colors, b"PrimaryText")?,
            secondary_text: read_color(self, &colors, b"SecondaryText")?,
        }))
    }
}
