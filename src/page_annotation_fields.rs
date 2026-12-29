//! Page annotation title strings.

use alloc::string::String;
use alloc::vec::Vec;

use crate::date::PdfDate;
use crate::document::Document;
use crate::error::Result;
use crate::object::{Dictionary, Object, ObjectId};
use crate::page::Rect;

/// One annotation's complete read model (§12.5).
#[derive(Debug, Clone, PartialEq)]
pub struct AnnotationDetail {
    /// The annotation object id, when it is indirect.
    pub id: Option<ObjectId>,
    /// The `/Subtype` name.
    pub subtype: String,
    /// The annotation rectangle in page user space.
    pub rect: Rect,
    /// The `/Contents` string, when present.
    pub contents: Option<String>,
    /// The `/F` annotation flags.
    pub flags: i64,
    /// The `/T` title string, when present.
    pub title: Option<String>,
    /// The `/Subj` subject string, when present.
    pub subject: Option<String>,
    /// The `/CA` constant opacity, defaulting to 1.
    pub opacity: f64,
    /// The `/M` modification date, when valid.
    pub modification_date: Option<PdfDate>,
    /// The `/NM` unique name, when present.
    pub unique_name: Option<String>,
    /// The effective border width from `/BS` or `/Border`.
    pub border_width: Option<f64>,
    /// The dash pattern from `/BS /D` or `/Border`.
    pub border_dashes: Vec<f64>,
    /// The `/C` colour components.
    pub colour: Vec<f64>,
    /// The `/QuadPoints` coordinate pairs.
    pub quad_points: Vec<(f64, f64)>,
}

impl Document {
    pub(crate) fn annotation_dicts(
        &self,
        index: usize,
    ) -> Result<Vec<(Option<ObjectId>, Dictionary)>> {
        let page = self.page(index)?;
        let entries = self.annotation_entries(&page)?;
        let mut out = Vec::with_capacity(entries.len());
        for entry in &entries {
            let Some(Object::Dictionary(dict)) = self.resolve_shallow(Some(entry))? else {
                continue;
            };
            let Some(subtype_value) = dict.get(b"Subtype") else {
                continue;
            };
            let Some(subtype) = self.resolve_shallow(Some(subtype_value))? else {
                continue;
            };
            if subtype.as_name().is_none() {
                continue;
            }
            let Some(rect_value) = dict.get(b"Rect") else {
                continue;
            };
            crate::navigate::rect_from_array(self, rect_value)?;
            out.push((entry.as_reference(), dict));
        }
        Ok(out)
    }

    /// The `/T` title strings of the page's annotations, `None` when absent.
    pub fn page_annotation_titles(&self, index: usize) -> Result<Vec<Option<String>>> {
        let mut out = Vec::new();
        for (_, dict) in self.annotation_dicts(index)? {
            let title = match dict.get(b"T") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::String(text)) => Some(crate::caps::text(&text)?),
                    _ => None,
                },
                None => None,
            };
            out.push(title);
        }
        Ok(out)
    }

    /// The `/NM` unique names of the page's annotations, `None` when absent.
    pub fn page_annotation_unique_names(&self, index: usize) -> Result<Vec<Option<String>>> {
        let mut out = Vec::new();
        for (_, dict) in self.annotation_dicts(index)? {
            let name = match dict.get(b"NM") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::String(text)) => Some(crate::caps::text(&text)?),
                    _ => None,
                },
                None => None,
            };
            out.push(name);
        }
        Ok(out)
    }

    /// The `/Subj` subject strings of the page's annotations, `None` when absent.
    pub fn page_annotation_subjects(&self, index: usize) -> Result<Vec<Option<String>>> {
        let mut out = Vec::new();
        for (_, dict) in self.annotation_dicts(index)? {
            let subject = match dict.get(b"Subj") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::String(text)) => Some(crate::caps::text(&text)?),
                    _ => None,
                },
                None => None,
            };
            out.push(subject);
        }
        Ok(out)
    }

    /// A finite `/CA` constant opacity, defaulting to 1.0 when absent or not a
    /// number.
    fn annotation_opacity(&self, dict: &Dictionary) -> Result<f64> {
        let Some(value) = dict.get(b"CA") else {
            return Ok(1.0);
        };
        match self.resolve_shallow(Some(value))? {
            Some(Object::Integer(value)) => Ok(value as f64),
            Some(Object::Real(value)) if value.is_finite() => Ok(value),
            Some(Object::Real(_)) => Err(crate::Error::malformed(
                "an annotation /CA must be a finite number",
            )),
            _ => Ok(1.0),
        }
    }

    /// The `/CA` constant opacities of the page's annotations, defaulting to 1.0.
    pub fn page_annotation_opacities(&self, index: usize) -> Result<Vec<f64>> {
        let mut out = Vec::new();
        for (_, dict) in self.annotation_dicts(index)? {
            out.push(self.annotation_opacity(&dict)?);
        }
        Ok(out)
    }

    /// The `/M` modification dates of the page's annotations, parsed; a
    /// malformed date reads as `None` rather than failing the page.
    pub fn page_annotation_dates(&self, index: usize) -> Result<Vec<Option<PdfDate>>> {
        let mut out = Vec::new();
        for (_, dict) in self.annotation_dicts(index)? {
            let date = match dict.get(b"M") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::String(text)) => PdfDate::parse(&crate::caps::text(&text)?).ok(),
                    _ => None,
                },
                None => None,
            };
            out.push(date);
        }
        Ok(out)
    }

    /// The `/CreationDate` creation dates of the page's annotations, parsed; a
    /// malformed date reads as `None` rather than failing the page.
    pub fn page_annotation_creation_dates(&self, index: usize) -> Result<Vec<Option<PdfDate>>> {
        let mut out = Vec::new();
        for (_, dict) in self.annotation_dicts(index)? {
            let date = match dict.get(b"CreationDate") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::String(text)) => PdfDate::parse(&crate::caps::text(&text)?).ok(),
                    _ => None,
                },
                None => None,
            };
            out.push(date);
        }
        Ok(out)
    }

    /// Complete details of the page's annotations, in `/Annots` order.
    pub fn page_annotation_details(&self, index: usize) -> Result<Vec<AnnotationDetail>> {
        let mut out = Vec::new();
        for (id, dict) in self.annotation_dicts(index)? {
            let Some(subtype_value) = dict.get(b"Subtype") else {
                continue;
            };
            let Some(subtype_object) = self.resolve_shallow(Some(subtype_value))? else {
                continue;
            };
            let Some(subtype_name) = subtype_object.as_name() else {
                continue;
            };
            let subtype = crate::caps::bytes(subtype_name)?;
            let rect = match dict.get(b"Rect") {
                Some(value) => crate::navigate::rect_from_array(self, value)?,
                None => continue,
            };
            let text = |key: &[u8]| -> Result<Option<String>> {
                match dict.get(key) {
                    Some(value) => match self.resolve_shallow(Some(value))? {
                        Some(Object::String(text)) => Ok(Some(crate::caps::text(&text)?)),
                        _ => Ok(None),
                    },
                    None => Ok(None),
                }
            };
            let contents = text(b"Contents")?;
            let title = text(b"T")?;
            let subject = text(b"Subj")?;
            let unique_name = text(b"NM")?;
            let flags = match dict.get(b"F") {
                Some(value) => self
                    .resolve_shallow(Some(value))?
                    .and_then(|value| value.as_integer())
                    .unwrap_or(0),
                None => 0,
            };
            let opacity = self.annotation_opacity(&dict)?;
            let modification_date = match dict.get(b"M") {
                Some(value) => match self.resolve_shallow(Some(value))? {
                    Some(Object::String(text)) => PdfDate::parse(&crate::caps::text(&text)?).ok(),
                    _ => None,
                },
                None => None,
            };
            let (border_width, border_dashes) = self.annotation_border(&dict)?;
            let colour = self.annotation_numbers(&dict, b"C")?;
            let quad_points = self.annotation_quad_points(&dict)?;
            out.push(AnnotationDetail {
                id,
                subtype,
                rect,
                contents,
                title,
                subject,
                opacity,
                modification_date,
                unique_name,
                border_width,
                border_dashes,
                colour,
                quad_points,
                flags,
            });
        }
        Ok(out)
    }

    /// One numeric annotation entry, following a reference without cloning the
    /// referenced object or descending into a nested array.
    fn annotation_number(&self, item: &Object) -> Result<Option<f64>> {
        match item {
            Object::Reference(id) => self.with_object(*id, |object| Ok(object.as_real())),
            other => Ok(other.as_real()),
        }
    }

    pub(crate) fn annotation_numbers(&self, dict: &Dictionary, key: &[u8]) -> Result<Vec<f64>> {
        let Some(value) = dict.get(key) else {
            return Ok(Vec::new());
        };
        // Check a direct array's length before resolving it: resolving clones
        // every referenced entry, so an oversized array of references could
        // expand before the ceiling below rejects it.
        if let Object::Array(items) = value
            && items.len() > 4096
        {
            return Err(crate::Error::TooMany {
                what: "annotation number array",
                limit: 4096,
            });
        }
        let resolved;
        let value = if matches!(value, Object::Reference(_)) {
            resolved = self.resolve_shallow(Some(value))?.unwrap_or(Object::Null);
            &resolved
        } else {
            value
        };
        let Some(items) = value.as_array() else {
            return Ok(Vec::new());
        };
        if items.len() > 4096 {
            return Err(crate::Error::TooMany {
                what: "annotation number array",
                limit: 4096,
            });
        }
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            let value = self
                .annotation_number(item)?
                .ok_or(crate::Error::Malformed {
                    what: "annotation number array entries must be numbers",
                    offset: None,
                })?;
            if !value.is_finite() {
                return Err(crate::Error::Malformed {
                    what: "annotation number array entries must be finite numbers",
                    offset: None,
                });
            }
            out.push(value);
        }
        Ok(out)
    }

    fn annotation_border(&self, dict: &Dictionary) -> Result<(Option<f64>, Vec<f64>)> {
        if let Some(bs) = dict.get(b"BS")
            && let Some(Object::Dictionary(bs)) = self.resolve_shallow(Some(bs))?
        {
            let width = match bs.get(b"W") {
                Some(value) => self.annotation_number(value)?,
                // Table 166: BorderStyle /W defaults to 1 when omitted.
                None => Some(1.0),
            };
            let dashes = match bs.get(b"D") {
                Some(value) => self.annotation_dashes(value)?,
                None => Vec::new(),
            };
            return Ok((width, dashes));
        }
        let Some(border) = dict.get(b"Border") else {
            return Ok((None, Vec::new()));
        };
        let resolved;
        let border = if matches!(border, Object::Reference(_)) {
            resolved = self.resolve_shallow(Some(border))?.unwrap_or(Object::Null);
            &resolved
        } else {
            border
        };
        let Some(items) = border.as_array() else {
            return Ok((None, Vec::new()));
        };
        let width = match items.get(2) {
            Some(value) => self.annotation_number(value)?,
            None => None,
        };
        // Table 166: /Border is [corner-radius-x corner-radius-y width dash-array].
        let dashes = match items.get(3) {
            Some(value) => self.annotation_dashes(value)?,
            None => Vec::new(),
        };
        Ok((width, dashes))
    }

    /// Resolve a dash-pattern array (either `/BS /D` or `/Border`'s fourth
    /// entry) into its numeric values, bounded at 4096 entries.
    pub(crate) fn annotation_dashes(&self, value: &Object) -> Result<Vec<f64>> {
        let resolved;
        let value = if matches!(value, Object::Reference(_)) {
            resolved = self.resolve_shallow(Some(value))?.unwrap_or(Object::Null);
            &resolved
        } else {
            value
        };
        let Some(items) = value.as_array() else {
            return Ok(Vec::new());
        };
        let mut out = Vec::with_capacity(items.len().min(4096));
        for item in items.iter().take(4096) {
            let number = self
                .annotation_number(item)?
                .ok_or(crate::Error::Malformed {
                    what: "annotation dash array entries must be numbers",
                    offset: None,
                })?;
            out.push(number);
        }
        Ok(out)
    }

    fn annotation_quad_points(&self, dict: &Dictionary) -> Result<Vec<(f64, f64)>> {
        let values = self.annotation_numbers(dict, b"QuadPoints")?;
        if !values.len().is_multiple_of(2) {
            return Err(crate::Error::malformed(
                "/QuadPoints must hold coordinate pairs",
            ));
        }
        Ok(values
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| (pair[0], pair[1]))
            .collect())
    }
}
