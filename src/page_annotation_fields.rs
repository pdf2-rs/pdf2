//! Page annotation title strings.

use alloc::string::String;
use alloc::vec::Vec;

use crate::date::PdfDate;
use crate::document::Document;
use crate::error::Result;
use crate::object::{Dictionary, Object};

impl Document {
    fn annotation_dicts(&self, index: usize) -> Result<Vec<Dictionary>> {
        let page = self.page(index)?;
        let entries = self.annotation_entries(&page)?;
        let mut out = Vec::with_capacity(entries.len());
        for entry in &entries {
            let Some(Object::Dictionary(dict)) = self.resolve(Some(entry))? else {
                continue;
            };
            let Some(subtype_value) = dict.get(b"Subtype") else {
                continue;
            };
            let Some(subtype) = self.resolve(Some(subtype_value))? else {
                continue;
            };
            if subtype.as_name().is_none() {
                continue;
            }
            let Some(rect_value) = dict.get(b"Rect") else {
                continue;
            };
            let Some(rect_object) = self.resolve(Some(rect_value))? else {
                continue;
            };
            crate::navigate::rect_from_array(self, &rect_object)?;
            out.push(dict);
        }
        Ok(out)
    }

    /// The `/T` title strings of the page's annotations, `None` when absent.
    pub fn page_annotation_titles(&self, index: usize) -> Result<Vec<Option<String>>> {
        let mut out = Vec::new();
        for dict in self.annotation_dicts(index)? {
            let title = match dict.get(b"T") {
                Some(value) => match self.resolve(Some(value))? {
                    Some(Object::String(text)) => Some(crate::caps::text(&text)?),
                    _ => None,
                },
                None => None,
            };
            out.push(title);
        }
        Ok(out)
    }

    /// The `/Subj` subject strings of the page's annotations, `None` when absent.
    pub fn page_annotation_subjects(&self, index: usize) -> Result<Vec<Option<String>>> {
        let mut out = Vec::new();
        for dict in self.annotation_dicts(index)? {
            let subject = match dict.get(b"Subj") {
                Some(value) => match self.resolve(Some(value))? {
                    Some(Object::String(text)) => Some(crate::caps::text(&text)?),
                    _ => None,
                },
                None => None,
            };
            out.push(subject);
        }
        Ok(out)
    }

    /// The `/CA` constant opacities of the page's annotations, defaulting to 1.0.
    pub fn page_annotation_opacities(&self, index: usize) -> Result<Vec<f64>> {
        let mut out = Vec::new();
        for dict in self.annotation_dicts(index)? {
            let opacity = match dict.get(b"CA") {
                Some(value) => match self.resolve(Some(value))? {
                    Some(Object::Integer(value)) => value as f64,
                    Some(Object::Real(value)) => value,
                    _ => 1.0,
                },
                None => 1.0,
            };
            out.push(opacity);
        }
        Ok(out)
    }

    /// The `/M` modification dates of the page's annotations, parsed.
    pub fn page_annotation_dates(&self, index: usize) -> Result<Vec<Option<PdfDate>>> {
        let mut out = Vec::new();
        for dict in self.annotation_dicts(index)? {
            let date = match dict.get(b"M") {
                Some(value) => match self.resolve(Some(value))? {
                    Some(Object::String(text)) => Some(PdfDate::parse(&crate::caps::text(&text)?)?),
                    _ => None,
                },
                None => None,
            };
            out.push(date);
        }
        Ok(out)
    }
}
