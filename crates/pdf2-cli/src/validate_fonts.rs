//! PDF/A font-embedding clauses shared by all profile parts.
//!
//! Simple fonts must carry `/FontFile`, `/FontFile2` or `/FontFile3` in their
//! descriptor. Composite `/Type0` fonts carry their descriptor on the
//! descendant CIDFont in `/DescendantFonts`, so checking the Type 0 dictionary
//! itself reports an embedded composite font as unembedded. Type 3 fonts are
//! defined by their embedded `/CharProcs` and are exempt from the descriptor
//! test. Fonts in Form XObject resources are checked too, with a visited-object
//! set and a resource budget so a cyclic resource graph terminates.

use pdf2::{Dictionary, Document, Object, ObjectId};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_DESCENDANTS: usize = 64;
const MAX_RESOURCE_DEPTH: usize = 16;
const MAX_RESOURCE_DICTIONARIES: usize = 1024;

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

fn clause(part: &[u8]) -> &'static str {
    match part {
        b"1" => "6.3.4",
        b"2" | b"3" => "6.2.11.4.1",
        _ => "6.2.10.4.1",
    }
}

/// Check that every font used on a page or inside a Form XObject has its
/// program embedded, using the clause numbering of `part` (`b"1"`..`b"4"`).
pub(crate) fn fonts_embedded(document: &Document, part: &[u8]) -> Vec<Finding> {
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut walker = Walker {
        document,
        part,
        clause: clause(part),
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

struct Walker<'a> {
    document: &'a Document,
    part: &'a [u8],
    clause: &'static str,
    findings: Vec<Finding>,
    seen_fonts: BTreeSet<ObjectId>,
    seen_xobjects: BTreeSet<ObjectId>,
    budget: usize,
}

impl Walker<'_> {
    fn resources(&mut self, resources: &Dictionary, depth: usize) {
        if depth > MAX_RESOURCE_DEPTH || self.budget == 0 {
            return;
        }
        self.budget -= 1;
        if let Some(fonts) = resources.get(b"Font")
            && let Some(fonts) = resolve_dict(self.document, fonts)
        {
            for (name, font) in fonts.iter() {
                if let Object::Reference(id) = font
                    && !self.seen_fonts.insert(*id)
                {
                    continue;
                }
                let Some(font) = resolve_dict(self.document, font) else {
                    continue;
                };
                self.font(&font, name);
            }
        }
        if let Some(xobjects) = resources.get(b"XObject")
            && let Some(xobjects) = resolve_dict(self.document, xobjects)
        {
            for (_, value) in xobjects.iter() {
                if let Object::Reference(id) = value
                    && !self.seen_xobjects.insert(*id)
                {
                    continue;
                }
                let Some(Object::Stream(stream)) = resolve(self.document, value) else {
                    continue;
                };
                let subtype = stream
                    .dict()
                    .get(b"Subtype")
                    .and_then(|value| resolve_name(self.document, value));
                if subtype.as_deref() == Some(b"Form")
                    && let Some(child) = stream.dict().get(b"Resources")
                    && let Some(child) = resolve_dict(self.document, child)
                {
                    self.resources(&child, depth + 1);
                }
            }
        }
    }

    fn font(&mut self, font: &Dictionary, name: &[u8]) {
        if font_has_embedded_program(self.document, font) {
            if self.part == b"4" {
                self.pdfa4_font_rules(font, name);
            }
            return;
        }
        if self.part == b"4" {
            self.pdfa4_font_rules(font, name);
        }
        let name = String::from_utf8_lossy(name);
        let subtype = font
            .get(b"Subtype")
            .and_then(|value| resolve_name(self.document, value));
        let detail = if subtype.as_deref() == Some(b"Type0") {
            format!(
                "composite font `/{name}` has no embedded program in its descendant CIDFont (/FontFile, /FontFile2 or /FontFile3)"
            )
        } else {
            format!("font `/{name}` has no embedded program (/FontFile, /FontFile2 or /FontFile3)")
        };
        self.findings.push(Finding {
            check: "pdfa-font",
            clause: self.clause,
            detail,
        });
    }

    /// §6.2.10.3.2-1: an embedded Type 2 CIDFont shall carry
    /// `/CIDToGIDMap` as a stream or the name `/Identity`.
    fn pdfa4_font_rules(&mut self, font: &Dictionary, name: &[u8]) {
        let subtype = font
            .get(b"Subtype")
            .and_then(|value| resolve_name(self.document, value));
        if subtype.as_deref() != Some(b"Type0") {
            return;
        }
        let Some(descendants) = font.get(b"DescendantFonts") else {
            return;
        };
        let Some(Object::Array(items)) = resolve(self.document, descendants) else {
            return;
        };
        for item in items.iter().take(MAX_DESCENDANTS) {
            let Some(descendant) = resolve_dict(self.document, item) else {
                continue;
            };
            let subtype = descendant
                .get(b"Subtype")
                .and_then(|value| resolve_name(self.document, value));
            if subtype.as_deref() != Some(b"CIDFontType2")
                || !descriptor_has_program(self.document, &descendant)
            {
                continue;
            }
            let valid = match descendant.get(b"CIDToGIDMap") {
                None => false,
                Some(value) => match resolve(self.document, value) {
                    Some(Object::Stream(_)) => true,
                    Some(Object::Name(name)) => name == b"Identity",
                    _ => false,
                },
            };
            if !valid {
                let name = String::from_utf8_lossy(name);
                self.findings.push(Finding {
                    check: "pdfa-cidmap",
                    clause: "6.2.10.3.2",
                    detail: format!(
                        "composite font `/{name}` has an embedded CIDFontType2 without a /CIDToGIDMap stream or /Identity"
                    ),
                });
            }
        }
    }
}

fn font_has_embedded_program(document: &Document, font: &Dictionary) -> bool {
    let subtype = font
        .get(b"Subtype")
        .and_then(|value| resolve_name(document, value));
    if subtype.as_deref() == Some(b"Type3") {
        return true;
    }
    if subtype.as_deref() == Some(b"Type0") {
        let Some(descendants) = font.get(b"DescendantFonts") else {
            return false;
        };
        let Some(descendants) = resolve(document, descendants) else {
            return false;
        };
        let Object::Array(items) = descendants else {
            return false;
        };
        if items.is_empty() {
            return false;
        }
        return items.iter().take(MAX_DESCENDANTS).all(|item| {
            resolve_dict(document, item)
                .is_some_and(|descendant| descriptor_has_program(document, &descendant))
        });
    }
    descriptor_has_program(document, font)
}

fn descriptor_has_program(document: &Document, font: &Dictionary) -> bool {
    let Some(descriptor) = font.get(b"FontDescriptor") else {
        return false;
    };
    let Some(descriptor) = resolve_dict(document, descriptor) else {
        return false;
    };
    let keys: [&[u8]; 3] = [b"FontFile", b"FontFile2", b"FontFile3"];
    keys.iter().any(|key| match descriptor.get(key) {
        Some(Object::Reference(id)) => matches!(document.get_object(*id), Ok(Object::Stream(_))),
        Some(Object::Stream(_)) => true,
        _ => false,
    })
}
