//! PDF/A TrueType character-encoding clauses (ISO 19005-1 §6.3.7; ISO
//! 19005-2/3 §6.2.11.6; ISO 19005-4 §6.2.10.6).
//!
//! A non-symbolic TrueType font shall use `/WinAnsiEncoding` or
//! `/MacRomanEncoding` (directly or as its encoding dictionary's
//! `/BaseEncoding`), and a symbolic TrueType font shall carry no `/Encoding`
//! entry. Fonts are reached from page and Form XObject resources with a
//! visited-object set and a resource budget.

use pdf2::{Dictionary, Document, Object, ObjectId};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_RESOURCE_DEPTH: usize = 16;
const MAX_RESOURCE_DICTIONARIES: usize = 1024;

fn clause(part: &[u8]) -> &'static str {
    match part {
        b"1" => "6.3.7",
        b"2" | b"3" => "6.2.11.6",
        _ => "6.2.10.6",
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

fn base_encoding_ok(name: Option<&[u8]>) -> bool {
    matches!(name, Some(b"WinAnsiEncoding" | b"MacRomanEncoding"))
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
            check: "pdfa-font-encoding",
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
        if subtype.as_deref() != Some(b"TrueType") {
            return;
        }
        let Some(descriptor) = font
            .get(b"FontDescriptor")
            .and_then(|value| resolve_dict(self.document, value))
        else {
            return;
        };
        let Some(flags) = descriptor
            .get(b"Flags")
            .and_then(|value| resolve(self.document, value))
            .and_then(|value| value.as_integer())
        else {
            return;
        };
        let symbolic = flags & 4 != 0;
        let name_text = String::from_utf8_lossy(name);
        let encoding = font.get(b"Encoding");
        if symbolic {
            let present = encoding
                .map(|value| resolve(self.document, value))
                .is_some_and(|value| !matches!(value, None | Some(Object::Null)));
            if present {
                self.push(format!(
                    "symbolic TrueType font `/{name_text}` carries an /Encoding entry, which {} forbids for symbolic TrueType fonts",
                    label(self.part)
                ));
            }
            return;
        }
        let Some(encoding) = encoding else {
            self.push(format!(
                "non-symbolic TrueType font `/{name_text}` has no /Encoding; {} requires /WinAnsiEncoding or /MacRomanEncoding",
                label(self.part)
            ));
            return;
        };
        match resolve(self.document, encoding) {
            None | Some(Object::Null) => self.push(format!(
                "non-symbolic TrueType font `/{name_text}` has no /Encoding; {} requires /WinAnsiEncoding or /MacRomanEncoding",
                label(self.part)
            )),
            Some(Object::Name(value)) => {
                if !base_encoding_ok(Some(&value)) {
                    self.push(format!(
                        "non-symbolic TrueType font `/{name_text}` has /Encoding /{}; {} requires /WinAnsiEncoding or /MacRomanEncoding",
                        String::from_utf8_lossy(&value),
                        label(self.part)
                    ));
                }
            }
            Some(Object::Dictionary(dict)) => {
                let base = dict
                    .get(b"BaseEncoding")
                    .and_then(|value| resolve_name(self.document, value));
                if !base_encoding_ok(base.as_deref()) {
                    let found = base.as_deref().map_or_else(
                        || "missing".to_owned(),
                        |value| format!("/{}", String::from_utf8_lossy(value)),
                    );
                    self.push(format!(
                        "non-symbolic TrueType font `/{name_text}` has encoding dictionary /BaseEncoding {found}; {} requires /WinAnsiEncoding or /MacRomanEncoding",
                        label(self.part)
                    ));
                }
            }
            Some(_) => self.push(format!(
                "non-symbolic TrueType font `/{name_text}` has an /Encoding that is not a name or an encoding dictionary"
            )),
        }
    }
}

/// Run the TrueType character-encoding clauses for the PDF/A part named by
/// `part`.
pub(crate) fn font_encoding_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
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
        if let Some(resources) = page.resources.as_ref() {
            walker.resources(resources, 0);
        }
    }
    walker.findings
}
