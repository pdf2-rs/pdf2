//! Annotation intent (`/IT`) reads for Line, Polygon, PolyLine and FreeText
//! annotations (§12.5.6.7 Table 178, §12.5.6.9 Table 181, §12.5.6.6 Table 174).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;

/// The `/IT` intents defined for `/Line` annotations (Table 178).
pub const LINE_ANNOTATION_INTENTS: [&str; 2] = ["LineArrow", "LineDimension"];

/// The `/IT` intents defined for `/Polygon` and `/PolyLine` annotations
/// (Table 181).
pub const POLYGON_ANNOTATION_INTENTS: [&str; 3] =
    ["PolygonCloud", "PolyLineDimension", "PolygonDimension"];

/// The `/IT` intents defined for `/FreeText` annotations (Table 174).
pub const FREE_TEXT_ANNOTATION_INTENTS: [&str; 3] =
    ["FreeText", "FreeTextCallout", "FreeTextTypeWriter"];

/// Whether `intent` is accepted for an annotation of `subtype`.
///
/// Known subtypes (`Line`, `Polygon`, `PolyLine`, `FreeText`) are validated
/// against their standard tables; every other subtype accepts any non-empty
/// name.
pub(crate) fn valid_annotation_intent(subtype: &str, intent: &str) -> bool {
    match subtype {
        "Line" => LINE_ANNOTATION_INTENTS.contains(&intent),
        "Polygon" | "PolyLine" => POLYGON_ANNOTATION_INTENTS.contains(&intent),
        "FreeText" => FREE_TEXT_ANNOTATION_INTENTS.contains(&intent),
        _ => !intent.is_empty(),
    }
}

impl Document {
    /// The `/IT` intent names of the page's annotations, in `/Annots` order.
    ///
    /// An annotation without `/IT` (or with a null `/IT`) contributes `None`.
    /// A `/IT` must resolve to a non-empty name within the crate's name
    /// cap. Known subtypes are validated: `/Line` accepts `LineArrow` and
    /// `LineDimension`; `/Polygon` and `/PolyLine` accept `PolygonCloud`,
    /// `PolyLineDimension` and `PolygonDimension`; `/FreeText` accepts
    /// `FreeText`, `FreeTextCallout` and `FreeTextTypeWriter`. Any other
    /// subtype accepts any non-empty bounded name. A non-name or an intent
    /// outside its subtype's set is refused as malformed.
    pub fn page_annotation_intents(&self, index: usize) -> Result<Vec<Option<String>>> {
        let entries = self.annotation_dicts(index)?;
        let mut out = Vec::with_capacity(entries.len());
        for (_, dict) in entries {
            let value = match dict.get(b"IT") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::Name(name)) => {
                        if name.iter().any(|byte| *byte < 0x20 || *byte == 0x7f) {
                            return Err(Error::malformed(
                                "an annotation /IT must not contain control characters",
                            ));
                        }
                        let intent = crate::caps::bytes(&name)?;
                        if intent.is_empty() {
                            return Err(Error::malformed("an annotation /IT must not be empty"));
                        }
                        if !valid_annotation_intent(dict.subtype(), &intent) {
                            return Err(Error::malformed(
                                "an annotation /IT is not valid for its subtype",
                            ));
                        }
                        Some(intent)
                    }
                    Some(Object::Null) | None => None,
                    _ => return Err(Error::malformed("an annotation /IT must be a name")),
                },
                None => None,
            };
            out.push(value);
        }
        Ok(out)
    }
}
