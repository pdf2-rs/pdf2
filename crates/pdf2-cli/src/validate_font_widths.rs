//! PDF/A simple-font metric clauses (ISO 19005-1 §6.3.2; ISO 19005-2/3
//! §6.2.11.2; ISO 19005-4 §6.2.10.2).
//!
//! A simple font (Type 1, MMType1, TrueType or Type 3) shall carry integer
//! `/FirstChar` and `/LastChar` entries and a `/Widths` array holding exactly
//! `LastChar - FirstChar + 1` entries, except for the standard 14 fonts.
//! Fonts are reached from page and Form XObject resources with a visited set
//! and a resource budget so a cyclic resource graph terminates.

use pdf2::{Dictionary, Document, Object, ObjectId};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_RESOURCE_DEPTH: usize = 16;
const MAX_RESOURCE_DICTIONARIES: usize = 1024;

fn clause(part: &[u8]) -> &'static str {
    match part {
        b"1" => "6.3.2",
        b"2" | b"3" => "6.2.11.2",
        _ => "6.2.10.2",
    }
}

fn label(part: &[u8]) -> &'static str {
    match part {
        b"1" => "PDF/A-1",
        b"2" => "PDF/A-2",
        b"3" => "PDF/A-3",
        _ => "PDF/A-4",
    }
}

fn resolve(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

fn resolve_dict(document: &Document, object: &Object) -> Option<Dictionary> {
    match resolve(document, object)? {
        Object::Dictionary(dict) => Some(dict),
        _ => None,
    }
}

fn resolve_name(document: &Document, object: &Object) -> Option<Vec<u8>> {
    match resolve(document, object)? {
        Object::Name(name) => Some(name),
        _ => None,
    }
}

fn resolve_integer(document: &Document, object: &Object) -> Option<i64> {
    match resolve(document, object)? {
        Object::Integer(value) => Some(value),
        _ => None,
    }
}

fn resolve_array(document: &Document, object: &Object) -> Option<Vec<Object>> {
    match resolve(document, object)? {
        Object::Array(items) => Some(items),
        _ => None,
    }
}

fn simple_subtype(subtype: Option<&[u8]>) -> bool {
    matches!(
        subtype,
        Some(b"Type1" | b"MMType1" | b"TrueType" | b"Type3")
    )
}

/// Whether `/BaseFont` names one of the standard 14 fonts, which are exempt
/// from the required simple-font metric entries.
fn standard_14(document: &Document, font: &Dictionary) -> bool {
    let Some(base) = font
        .get(b"BaseFont")
        .and_then(|value| resolve_name(document, value))
    else {
        return false;
    };
    let base = match base.iter().position(|&byte| byte == b'+') {
        Some(6) if base.len() > 7 => &base[7..],
        _ => &base[..],
    };
    matches!(
        base,
        b"Courier"
            | b"Courier-Bold"
            | b"Courier-Oblique"
            | b"Courier-BoldOblique"
            | b"Helvetica"
            | b"Helvetica-Bold"
            | b"Helvetica-Oblique"
            | b"Helvetica-BoldOblique"
            | b"Times-Roman"
            | b"Times-Bold"
            | b"Times-Italic"
            | b"Times-BoldItalic"
            | b"Symbol"
            | b"ZapfDingbats"
    )
}

struct Walker<'a> {
    document: &'a Document,
    part: &'a [u8],
    findings: Vec<Finding>,
    seen_fonts: BTreeSet<ObjectId>,
    seen_xobjects: BTreeSet<ObjectId>,
    budget: usize,
}

impl Walker<'_> {
    fn push(&mut self, detail: String) {
        self.findings.push(Finding {
            check: "pdfa-font-widths",
            clause: clause(self.part),
            detail,
        });
    }

    fn resources(&mut self, resources: &Dictionary, depth: usize) {
        if depth > MAX_RESOURCE_DEPTH || self.budget == 0 {
            return;
        }
        self.budget -= 1;
        if let Some(fonts) = resources
            .get(b"Font")
            .and_then(|value| resolve_dict(self.document, value))
        {
            for (name, value) in fonts.iter() {
                if self.budget == 0 {
                    break;
                }
                if let Object::Reference(id) = value
                    && !self.seen_fonts.insert(*id)
                {
                    continue;
                }
                let Some(font) = resolve_dict(self.document, value) else {
                    continue;
                };
                self.font(&font, name);
            }
        }
        if let Some(xobjects) = resources
            .get(b"XObject")
            .and_then(|value| resolve_dict(self.document, value))
        {
            for (_, value) in xobjects.iter() {
                if self.budget == 0 {
                    break;
                }
                if let Object::Reference(id) = value
                    && !self.seen_xobjects.insert(*id)
                {
                    continue;
                }
                self.budget -= 1;
                let Some(Object::Stream(stream)) = resolve(self.document, value) else {
                    continue;
                };
                let subtype = stream
                    .dict()
                    .get(b"Subtype")
                    .and_then(|value| resolve_name(self.document, value));
                if subtype.as_deref() == Some(b"Form")
                    && let Some(child) = stream
                        .dict()
                        .get(b"Resources")
                        .and_then(|value| resolve_dict(self.document, value))
                {
                    self.resources(&child, depth + 1);
                }
            }
        }
    }

    fn font(&mut self, font: &Dictionary, name: &[u8]) {
        let subtype = font
            .get(b"Subtype")
            .and_then(|value| resolve_name(self.document, value));
        if !simple_subtype(subtype.as_deref()) || standard_14(self.document, font) {
            return;
        }
        let name_text = String::from_utf8_lossy(name);
        let first = font
            .get(b"FirstChar")
            .and_then(|value| resolve_integer(self.document, value));
        let last = font
            .get(b"LastChar")
            .and_then(|value| resolve_integer(self.document, value));
        let widths_entry = font.get(b"Widths");
        let widths = widths_entry.and_then(|value| resolve_array(self.document, value));
        if first.is_none() {
            self.push(format!(
                "font `/{name_text}` has no integer /FirstChar, which {} requires for a simple font",
                label(self.part)
            ));
        }
        if last.is_none() {
            self.push(format!(
                "font `/{name_text}` has no integer /LastChar, which {} requires for a simple font",
                label(self.part)
            ));
        }
        match widths_entry {
            None => self.push(format!(
                "font `/{name_text}` has no /Widths array, which {} requires for a simple font",
                label(self.part)
            )),
            Some(_) if widths.is_none() => self.push(format!(
                "font `/{name_text}` has a /Widths entry that is not an array, which {} requires for a simple font",
                label(self.part)
            )),
            _ => {}
        }
        if let (Some(first), Some(last), Some(widths)) = (first, last, widths) {
            if first > last {
                self.push(format!(
                    "font `/{name_text}` has /FirstChar {first} greater than /LastChar {last}"
                ));
            } else {
                let expected = last as i128 - first as i128 + 1;
                if widths.len() as i128 != expected {
                    self.push(format!(
                        "font `/{name_text}` has {} /Widths entries but /LastChar - /FirstChar + 1 is {expected}",
                        widths.len()
                    ));
                }
            }
        }
    }
}

/// Run the simple-font metric clause for the PDF/A part named by `part`.
pub(crate) fn font_width_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut walker = Walker {
        document,
        part,
        findings: Vec::new(),
        seen_fonts: BTreeSet::new(),
        seen_xobjects: BTreeSet::new(),
        budget: MAX_RESOURCE_DICTIONARIES,
    };
    for page in &pages {
        if let Some(resources) = &page.resources {
            walker.resources(resources, 0);
        }
    }
    walker.findings
}
