//! Measurement dictionaries (§12.9) on pages and annotations.

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::{Dictionary, Object};

/// A `/Measure` dictionary attached to a page or annotation.
///
/// The standard defines `/Type /Measure` with an optional `/Subtype`; the
/// rectilinear subtype carries `/R`, a human-readable scale ratio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Measurement {
    /// `/Subtype` name, empty when the dictionary states none.
    pub subtype: String,
    /// `/R` scale ratio, when present.
    pub scale_ratio: Option<String>,
}

impl Document {
    /// Read the measurement dictionaries on a page and its annotations.
    ///
    /// The page's own `/Measure` comes first, then annotation dictionaries in
    /// `/Annots` order. A page without any returns an empty list.
    pub fn measurements(&self, page_index: usize) -> Result<Vec<Measurement>> {
        let Some(page_id) = self.with_pages(|pages| pages.get(page_index).map(|page| page.id))?
        else {
            return Err(Error::Malformed {
                what: "page index is past the last page",
                offset: None,
            });
        };
        let mut out = Vec::new();
        if let Some(id) = page_id
            && let Some(dict) = self.get_object(id)?.as_dict()
        {
            if let Some(measure) = dict.get(b"Measure")
                && let Some(parsed) = self.parse_measurement(measure)?
            {
                out.push(parsed);
            }
            if let Some(annots) = dict.get(b"Annots") {
                if let Object::Array(items) = annots
                    && items.len() > 4096
                {
                    return Err(Error::TooMany {
                        what: "page annotation entries",
                        limit: 4096,
                    });
                }
                if let Some(Object::Array(items)) = self.resolve_shallow(Some(annots))? {
                    if items.len() > 4096 {
                        return Err(Error::TooMany {
                            what: "page annotation entries",
                            limit: 4096,
                        });
                    }
                    for item in &items {
                        if let Some(Object::Dictionary(annotation)) =
                            self.resolve_shallow(Some(item))?
                            && let Some(measure) = annotation.get(b"Measure")
                            && let Some(parsed) = self.parse_measurement(measure)?
                        {
                            out.push(parsed);
                        }
                    }
                }
            }
        }
        Ok(out)
    }

    /// Read one annotation's `/Measure` dictionary (§12.9, §12.10).
    ///
    /// Returns `None` when the annotation carries no `/Measure` dictionary.
    /// A geospatial dictionary is returned with its `/GEO` subtype and no
    /// scale ratio; a page or annotation index past the end, or an entry that
    /// is not an annotation dictionary, is an error.
    pub fn annotation_measure(
        &self,
        page_index: usize,
        annotation_index: usize,
    ) -> Result<Option<Measurement>> {
        let dictionary = self.annotation_dictionary_at(page_index, annotation_index)?;
        let Some(measure) = dictionary.get(b"Measure") else {
            return Ok(None);
        };
        self.parse_measurement(measure)
    }

    /// Resolve one page annotation dictionary and require that it is an
    /// annotation: a dictionary with `/Type /Annot` when `/Type` is stated and
    /// a `/Subtype` name.
    pub(crate) fn annotation_dictionary_at(
        &self,
        page_index: usize,
        annotation_index: usize,
    ) -> Result<Dictionary> {
        let page = self.page(page_index)?;
        let entries = self.annotation_entries(&page)?;
        let entry = entries
            .get(annotation_index)
            .ok_or_else(|| Error::malformed("annotation index is past the last annotation"))?;
        let Some(Object::Dictionary(dictionary)) = self.resolve_shallow(Some(entry))? else {
            return Err(Error::malformed("annotation is not a dictionary"));
        };
        if let Some(kind) = dictionary.get(b"Type")
            && let Some(Object::Name(name)) = self.resolve_shallow(Some(kind))?
            && name != b"Annot"
        {
            return Err(Error::malformed("the target is not an annotation"));
        }
        let subtype = match dictionary.get(b"Subtype") {
            Some(value) => self.resolve_shallow(Some(value))?,
            None => None,
        };
        if !matches!(subtype, Some(Object::Name(_))) {
            return Err(Error::malformed("the target is not an annotation"));
        }
        Ok(dictionary)
    }

    pub(crate) fn parse_measurement(&self, object: &Object) -> Result<Option<Measurement>> {
        let Some(Object::Dictionary(dict)) = self.resolve_shallow(Some(object))? else {
            return Ok(None);
        };
        if let Some(kind) = dict.get(b"Type")
            && let Some(name) = self
                .resolve_shallow(Some(kind))?
                .as_ref()
                .and_then(Object::as_name)
            && name != b"Measure"
        {
            return Ok(None);
        }
        let subtype = self
            .string_or_name(dict.get(b"Subtype"))?
            .unwrap_or_default();
        let scale_ratio = self.string_or_name(dict.get(b"R"))?;
        Ok(Some(Measurement {
            subtype,
            scale_ratio,
        }))
    }

    fn string_or_name(&self, value: Option<&Object>) -> Result<Option<String>> {
        let Some(value) = value else {
            return Ok(None);
        };
        Ok(match self.resolve_shallow(Some(value))? {
            Some(Object::String(string)) => Some(crate::caps::text(&string)?),
            Some(Object::Name(name)) => Some(crate::caps::bytes(&name)?),
            _ => None,
        })
    }
}
