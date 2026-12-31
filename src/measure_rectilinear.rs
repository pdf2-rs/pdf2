//! Rectilinear measure number-format and coordinate arrays
//! (§12.9.1 Tables 267-268).

use alloc::string::String;
use alloc::vec::Vec;

use crate::document::Document;
use crate::error::{Error, Result};
use crate::object::Object;

/// Ceiling on number-format array elements and dictionary entries, matching
/// the geospatial reader's limit (§12.10).
const MAX_ENTRIES: usize = 4096;

/// A number format dictionary (§12.9.1 Table 268).
///
/// One entry in a rectilinear `/X`, `/Y`, `/D`, `/A`, `/T` or `/S` array: a
/// unit label, the conversion factor from the previous unit, and optional
/// display controls.
#[derive(Debug, Clone, PartialEq)]
pub struct NumberFormat {
    /// `/U` unit label shown in a user interface.
    pub unit: String,
    /// `/C` conversion factor from the previous number format's unit.
    pub conversion: f64,
    /// `/F` fractional display mode (`D`, `F`, `R` or `T`), when present.
    pub fraction: Option<String>,
    /// `/D` precision or denominator, when present.
    pub precision: Option<i64>,
    /// `/FD` whether trailing zeros or fractions stay unreduced, when present.
    pub fixed: Option<bool>,
    /// `/RT` thousands separator text, when present.
    pub thousands_separator: Option<String>,
    /// `/RD` decimal separator text, when present.
    pub decimal_separator: Option<String>,
    /// `/PS` text placed before the unit label, when present.
    pub prefix: Option<String>,
    /// `/SS` text placed after the unit label, when present.
    pub suffix: Option<String>,
    /// `/O` label position (`S` suffix or `P` prefix), when present.
    pub label_position: Option<String>,
}

/// Rectilinear measure number-format and coordinate arrays (§12.9.1 Table
/// 267).
///
/// The modeled entries are `/X`, `/Y`, `/D`, `/A`, `/T` and `/S` number
/// format arrays, the `/O` origin coordinate pair and the `/CYX` factor.
/// Existing `/R` scale ratios, `/Type`, `/Subtype` and unrelated dictionary
/// entries are owned by [`Measurement`](crate::Measurement) and preserved by
/// the array setters and clearers.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RectilinearMeasure {
    /// `/X` number format array for x-axis changes, empty when absent.
    pub x: Vec<NumberFormat>,
    /// `/Y` number format array for y-axis changes, empty when absent.
    pub y: Vec<NumberFormat>,
    /// `/D` number format array for distances, empty when absent.
    pub distance: Vec<NumberFormat>,
    /// `/A` number format array for areas, empty when absent.
    pub area: Vec<NumberFormat>,
    /// `/T` number format array for angles, empty when absent.
    pub angle: Vec<NumberFormat>,
    /// `/S` number format array for slopes, empty when absent.
    pub slope: Vec<NumberFormat>,
    /// `/O` measurement coordinate origin in default user space, when present.
    pub origin: Option<[f64; 2]>,
    /// `/CYX` factor converting the largest y unit to the largest x unit, when
    /// present.
    pub cyx: Option<f64>,
}

impl Document {
    /// Read a page's rectilinear measure arrays (§12.9.1 Tables 267-268).
    ///
    /// Returns `None` when the page has no `/Measure`, its `/Measure` is not
    /// a dictionary, its `/Type` name is not `/Measure`, or its `/Subtype`
    /// name is not `/RL` (an absent subtype defaults to `/RL`). Malformed
    /// modeled entries and non-name `/Type` or `/Subtype` values are errors
    /// rather than partial values.
    pub fn page_rectilinear_measure(
        &self,
        page_index: usize,
    ) -> Result<Option<RectilinearMeasure>> {
        let page_id = self.with_page(page_index, |page| Ok(page.id))?;
        let Some(id) = page_id else {
            return Ok(None);
        };
        let Object::Dictionary(dict) = self.get_object(id)? else {
            return Ok(None);
        };
        let Some(measure) = dict.get(b"Measure") else {
            return Ok(None);
        };
        self.parse_rectilinear_measure(measure)
    }

    /// Read one annotation's rectilinear measure arrays (§12.9.1).
    ///
    /// Returns `None` when the annotation has no `/Measure`, its `/Measure`
    /// is not a rectilinear dictionary, its `/Type` name is not `/Measure`,
    /// or its `/Subtype` name is not `/RL`. Malformed entries, including
    /// non-name `/Type` or `/Subtype` values, are errors. A page or
    /// annotation index past the end, or a target that is not an annotation,
    /// is an error.
    pub fn annotation_rectilinear_measure(
        &self,
        page_index: usize,
        annotation_index: usize,
    ) -> Result<Option<RectilinearMeasure>> {
        let dictionary = self.annotation_dictionary_at(page_index, annotation_index)?;
        let Some(measure) = dictionary.get(b"Measure") else {
            return Ok(None);
        };
        self.parse_rectilinear_measure(measure)
    }

    pub(crate) fn parse_rectilinear_measure(
        &self,
        value: &Object,
    ) -> Result<Option<RectilinearMeasure>> {
        let Some(Object::Dictionary(measure)) = self.resolve_shallow(Some(value))? else {
            return Ok(None);
        };
        if measure.entries().len() > MAX_ENTRIES {
            return Err(Error::TooMany {
                what: "a rectilinear /Measure dictionary's entries",
                limit: MAX_ENTRIES,
            });
        }
        if let Some(kind) = measure.get(b"Type")
            && self.rectilinear_name(
                kind,
                "a rectilinear /Measure dictionary's /Type must be a name",
            )? != b"Measure"
        {
            return Ok(None);
        }
        if let Some(subtype) = measure.get(b"Subtype")
            && self.rectilinear_name(
                subtype,
                "a rectilinear /Measure dictionary's /Subtype must be a name",
            )? != b"RL"
        {
            return Ok(None);
        }
        let x = self.number_formats(measure.get(b"X"))?;
        let y = self.number_formats(measure.get(b"Y"))?;
        let distance = self.number_formats(measure.get(b"D"))?;
        let area = self.number_formats(measure.get(b"A"))?;
        let angle = self.number_formats(measure.get(b"T"))?;
        let slope = self.number_formats(measure.get(b"S"))?;
        let origin = match measure.get(b"O") {
            Some(value) => Some(self.origin(value)?),
            None => None,
        };
        let cyx = match measure.get(b"CYX") {
            Some(value) => Some(self.number(value, "a rectilinear /CYX factor must be a number")?),
            None => None,
        };
        Ok(Some(RectilinearMeasure {
            x,
            y,
            distance,
            area,
            angle,
            slope,
            origin,
            cyx,
        }))
    }

    fn number_formats(&self, value: Option<&Object>) -> Result<Vec<NumberFormat>> {
        let Some(value) = value else {
            return Ok(Vec::new());
        };
        // Check a direct array's length before `resolve_shallow` clones it, so
        // a small crafted array repeating one large referenced object cannot
        // allocate its size thousands of times before the ceiling below.
        if let Object::Array(items) = value
            && items.len() > MAX_ENTRIES
        {
            return Err(Error::TooMany {
                what: "a rectilinear number format array's entries",
                limit: MAX_ENTRIES,
            });
        }
        let Some(Object::Array(items)) = self.resolve_shallow(Some(value))? else {
            return Err(Error::malformed(
                "a rectilinear number format array must be an array",
            ));
        };
        if items.len() > MAX_ENTRIES {
            return Err(Error::TooMany {
                what: "a rectilinear number format array's entries",
                limit: MAX_ENTRIES,
            });
        }
        let mut out = Vec::with_capacity(items.len());
        for item in &items {
            out.push(self.number_format(item)?);
        }
        Ok(out)
    }

    fn number_format(&self, value: &Object) -> Result<NumberFormat> {
        let Some(Object::Dictionary(dict)) = self.resolve_shallow(Some(value))? else {
            return Err(Error::malformed(
                "a rectilinear number format entry must be a dictionary",
            ));
        };
        if dict.entries().len() > MAX_ENTRIES {
            return Err(Error::TooMany {
                what: "a rectilinear number format dictionary's entries",
                limit: MAX_ENTRIES,
            });
        }
        if let Some(kind) = dict.get(b"Type")
            && self.rectilinear_name(kind, "a number format dictionary's /Type must be a name")?
                != b"NumberFormat"
        {
            return Err(Error::malformed(
                "a number format dictionary's /Type must be /NumberFormat",
            ));
        }
        let unit = self.required_text(
            dict.get(b"U"),
            "a number format dictionary requires a text /U entry",
        )?;
        let conversion = self.required_number(
            dict.get(b"C"),
            "a number format dictionary requires a numeric /C entry",
        )?;
        let fraction = match self.optional_name(dict.get(b"F"))? {
            Some(name) if name.is_empty() => {
                return Err(Error::malformed("a number format /F must not be empty"));
            }
            Some(name) if matches!(name.as_str(), "D" | "F" | "R" | "T") => Some(name),
            Some(_) => {
                return Err(Error::malformed("a number format /F must be D, F, R or T"));
            }
            None => None,
        };
        let precision = match dict.get(b"D") {
            Some(value) => Some(self.required_integer(value)?),
            None => None,
        };
        let fixed = match dict.get(b"FD") {
            Some(value) => Some(match self.resolve_shallow(Some(value))? {
                Some(Object::Boolean(flag)) => flag,
                _ => {
                    return Err(Error::malformed(
                        "a rectilinear /FD entry must be a boolean",
                    ));
                }
            }),
            None => None,
        };
        let thousands_separator = self.optional_text(dict.get(b"RT"))?;
        let decimal_separator = self.optional_text(dict.get(b"RD"))?;
        let prefix = self.optional_text(dict.get(b"PS"))?;
        let suffix = self.optional_text(dict.get(b"SS"))?;
        let label_position = self.optional_name(dict.get(b"O"))?;
        Ok(NumberFormat {
            unit,
            conversion,
            fraction,
            precision,
            fixed,
            thousands_separator,
            decimal_separator,
            prefix,
            suffix,
            label_position,
        })
    }

    fn origin(&self, value: &Object) -> Result<[f64; 2]> {
        let Some(Object::Array(items)) = self.resolve_shallow(Some(value))? else {
            return Err(Error::malformed(
                "a rectilinear /O origin must be an array of two numbers",
            ));
        };
        if items.len() != 2 {
            return Err(Error::malformed(
                "a rectilinear /O origin must be an array of two numbers",
            ));
        }
        let x = self.number(&items[0], "a rectilinear /O origin must contain numbers")?;
        let y = self.number(&items[1], "a rectilinear /O origin must contain numbers")?;
        Ok([x, y])
    }

    fn required_text(&self, value: Option<&Object>, what: &'static str) -> Result<String> {
        match self.resolve_shallow(value)? {
            Some(Object::String(string)) => crate::caps::text(&string),
            _ => Err(Error::malformed(what)),
        }
    }

    fn optional_text(&self, value: Option<&Object>) -> Result<Option<String>> {
        let Some(value) = value else {
            return Ok(None);
        };
        match self.resolve_shallow(Some(value))? {
            Some(Object::String(string)) => Ok(Some(crate::caps::text(&string)?)),
            _ => Err(Error::malformed(
                "a rectilinear number format text entry must be a text string",
            )),
        }
    }

    fn rectilinear_name(&self, value: &Object, what: &'static str) -> Result<Vec<u8>> {
        match self.resolve_shallow(Some(value))? {
            Some(Object::Name(name)) => Ok(name),
            _ => Err(Error::malformed(what)),
        }
    }

    fn optional_name(&self, value: Option<&Object>) -> Result<Option<String>> {
        let Some(value) = value else {
            return Ok(None);
        };
        match self.resolve_shallow(Some(value))? {
            Some(Object::Name(name)) => Ok(Some(crate::caps::bytes(&name)?)),
            _ => Err(Error::malformed(
                "a rectilinear number format name entry must be a name",
            )),
        }
    }

    fn required_number(&self, value: Option<&Object>, what: &'static str) -> Result<f64> {
        let Some(value) = value else {
            return Err(Error::malformed(what));
        };
        self.number(value, what)
    }

    fn number(&self, value: &Object, what: &'static str) -> Result<f64> {
        let number = match self.resolve_shallow(Some(value))? {
            Some(Object::Integer(value)) => value as f64,
            Some(Object::Real(value)) => value,
            _ => return Err(Error::malformed(what)),
        };
        if !number.is_finite() {
            return Err(Error::malformed(what));
        }
        Ok(number)
    }

    fn required_integer(&self, value: &Object) -> Result<i64> {
        match self.resolve_shallow(Some(value))? {
            Some(Object::Integer(value)) if value > 0 => Ok(value),
            _ => Err(Error::malformed(
                "a rectilinear number format /D entry must be a positive integer",
            )),
        }
    }
}
