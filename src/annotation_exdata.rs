//! Common annotation `/ExData` external-data dictionary (§12.5.2 Table 166).
//!
//! A Markup3D or geospatial annotation carries an `/ExData` dictionary with
//! optional `/Type` and `/Subtype` names and a bounded set of attached scalar
//! entries. The model here is additive and parallel to the annotation
//! dictionary: it reads the entries in document order and refuses anything
//! outside the scalar value set.

use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

/// Maximum number of entries in an annotation `/ExData` dictionary,
/// including `/Type` and `/Subtype`.
pub const MAX_EXDATA_ENTRIES: usize = 4096;

/// One annotation's `/ExData` external-data dictionary (§12.5.2 Table 166).
#[derive(Debug, Clone, PartialEq)]
pub struct AnnotationExData {
    /// The dictionary's `/Type` name, when present.
    pub type_name: Option<String>,
    /// The dictionary's `/Subtype` name, when present.
    pub subtype: Option<String>,
    /// The attached entries other than `/Type` and `/Subtype`, in dictionary
    /// order.
    pub entries: Vec<(String, AnnotationExDataValue)>,
}

/// A scalar value in an annotation `/ExData` dictionary.
///
/// Nested arrays, dictionaries, streams and null are not part of the scalar
/// set and are refused by the reader.
#[derive(Debug, Clone, PartialEq)]
pub enum AnnotationExDataValue {
    /// A PDF name value.
    Name(String),
    /// A PDF text string value.
    Text(String),
    /// A PDF integer value.
    Integer(i64),
    /// A finite PDF real value.
    Real(f64),
    /// A PDF boolean value.
    Boolean(bool),
}

impl Document {
    /// The `/ExData` external-data dictionaries of the page's annotations, in
    /// `/Annots` order.
    ///
    /// An annotation without `/ExData` (or with an explicit `null`) contributes
    /// `None`. An indirect `/ExData` reference is resolved one level; `/Type`,
    /// `/Subtype` and entry values are likewise resolved shallowly. `/Type` and
    /// `/Subtype` must be names when present; entry values must be names, text
    /// strings, integers, finite reals or booleans. More than
    /// [`MAX_EXDATA_ENTRIES`] dictionary entries, an over-long name or text
    /// string, a non-finite real, or any other value type (including a nested
    /// array or dictionary, or a reference that does not resolve to a scalar)
    /// is refused as malformed or [`Error::TooMany`].
    pub fn page_annotation_exdata(&self, index: usize) -> Result<Vec<Option<AnnotationExData>>> {
        let entries = self.annotation_dicts(index)?;
        let mut out = Vec::with_capacity(entries.len());
        for (_, dict) in entries {
            let Some(value) = dict.get(b"ExData") else {
                out.push(None);
                continue;
            };
            let resolved = self.resolve_shallow(Some(value))?;
            match resolved {
                None | Some(Object::Null) => out.push(None),
                Some(Object::Dictionary(dict)) => out.push(Some(self.exdata_from_dict(&dict)?)),
                Some(_) => {
                    return Err(Error::malformed(
                        "an annotation /ExData must be a dictionary",
                    ));
                }
            }
        }
        Ok(out)
    }

    fn exdata_from_dict(&self, dict: &Dictionary) -> Result<AnnotationExData> {
        if dict.len() > MAX_EXDATA_ENTRIES {
            return Err(Error::TooMany {
                what: "annotation /ExData entries",
                limit: MAX_EXDATA_ENTRIES,
            });
        }
        let type_name = self.exdata_name(
            dict.get(b"Type"),
            "an annotation /ExData /Type must be a name",
            "an annotation /ExData /Type must not be empty or contain NUL",
        )?;
        let subtype = self.exdata_name(
            dict.get(b"Subtype"),
            "an annotation /ExData /Subtype must be a name",
            "an annotation /ExData /Subtype must not be empty or contain NUL",
        )?;
        let mut entries = Vec::with_capacity(dict.len().saturating_sub(2));
        let mut seen = BTreeSet::new();
        for (key, value) in dict.entries() {
            if key.as_slice() == b"Type" || key.as_slice() == b"Subtype" {
                continue;
            }
            if key.is_empty() || key.contains(&0) {
                return Err(Error::malformed(
                    "an annotation /ExData entry key must not be empty or contain NUL",
                ));
            }
            let key = crate::caps::bytes(key)?;
            if !seen.insert(key.clone()) {
                return Err(Error::malformed(
                    "an annotation /ExData entry key must be unique",
                ));
            }
            let resolved = self.resolve_shallow(Some(value))?;
            let typed = match resolved {
                Some(Object::Name(name)) => AnnotationExDataValue::Name(crate::caps::bytes(&name)?),
                Some(Object::String(string)) => {
                    AnnotationExDataValue::Text(crate::caps::text(&string)?)
                }
                Some(Object::Integer(value)) => AnnotationExDataValue::Integer(value),
                Some(Object::Real(value)) if value.is_finite() => {
                    AnnotationExDataValue::Real(value)
                }
                Some(Object::Real(_)) => {
                    return Err(Error::malformed(
                        "an annotation /ExData real must be finite",
                    ));
                }
                Some(Object::Boolean(value)) => AnnotationExDataValue::Boolean(value),
                _ => {
                    return Err(Error::malformed(
                        "an annotation /ExData entry must be a name, text string, integer, finite real or boolean",
                    ));
                }
            };
            entries.push((key, typed));
        }
        Ok(AnnotationExData {
            type_name,
            subtype,
            entries,
        })
    }

    fn exdata_name(
        &self,
        value: Option<&Object>,
        what: &'static str,
        invalid: &'static str,
    ) -> Result<Option<String>> {
        let resolved = self.resolve_shallow(value)?;
        match resolved {
            None | Some(Object::Null) => Ok(None),
            Some(Object::Name(name)) => {
                if name.is_empty() || name.contains(&0) {
                    return Err(Error::malformed(invalid));
                }
                Ok(Some(crate::caps::bytes(&name)?))
            }
            Some(_) => Err(Error::malformed(what)),
        }
    }
}
