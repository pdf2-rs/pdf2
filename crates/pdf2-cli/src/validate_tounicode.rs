//! PDF/A-4 ToUnicode CMap clause (ISO 19005-4 §6.2.10.7, rule 6.2.10.7-1).
//!
//! If a font carries a `/ToUnicode` CMap, every Unicode value it specifies
//! shall be greater than zero and shall not be U+FEFF or U+FFFE. The CMap is
//! scanned with the bounded PDF token parser: in `bfchar` the second string of
//! each pair is a destination value, and in `bfrange` every string after the
//! first two (start and end) is a destination value.

use pdf2::{Dictionary, Document, Object, ObjectId, Parser, Token};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_RESOURCE_DEPTH: usize = 16;
const MAX_RESOURCE_DICTIONARIES: usize = 1024;
const MAX_CMAP_TOKENS: usize = 1_000_000;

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

/// Record the forbidden UTF-16BE code units in one destination string.
fn check_destination(destination: &[u8], forbidden: &mut BTreeSet<u16>) {
    if destination.len() < 2 || !destination.len().is_multiple_of(2) {
        return;
    }
    for chunk in destination.as_chunks::<2>().0 {
        let value = u16::from_be_bytes([chunk[0], chunk[1]]);
        if value == 0x0000 || value == 0xFEFF || value == 0xFFFE {
            forbidden.insert(value);
        }
    }
}

/// The forbidden Unicode values specified by a ToUnicode CMap stream.
fn forbidden_values(cmap: &[u8]) -> BTreeSet<u16> {
    let mut parser = Parser::new(cmap);
    let mut state = 0_u8; // 0 none, 1 bfchar, 2 bfrange
    let mut strings: Vec<Vec<u8>> = Vec::new();
    let mut forbidden = BTreeSet::new();
    let mut tokens = 0_usize;
    loop {
        if tokens >= MAX_CMAP_TOKENS {
            break;
        }
        tokens += 1;
        let Ok(token) = parser.next_token() else {
            break;
        };
        match token {
            Token::Eof => break,
            Token::String(text) => strings.push(text.into_bytes()),
            Token::Keyword(keyword) => match keyword.as_slice() {
                b"beginbfchar" => {
                    state = 1;
                    strings.clear();
                }
                b"endbfchar" => {
                    for pair in strings.chunks(2) {
                        if let [_, destination] = pair {
                            check_destination(destination, &mut forbidden);
                        }
                    }
                    state = 0;
                    strings.clear();
                }
                b"beginbfrange" => {
                    state = 2;
                    strings.clear();
                }
                b"endbfrange" => {
                    for destination in strings.iter().skip(2) {
                        check_destination(destination, &mut forbidden);
                    }
                    state = 0;
                    strings.clear();
                }
                _ => {
                    if state == 0 {
                        strings.clear();
                    }
                }
            },
            _ => {}
        }
    }
    forbidden
}

struct Walker<'a> {
    document: &'a Document,
    findings: Vec<Finding>,
    seen_fonts: BTreeSet<ObjectId>,
    seen_xobjects: BTreeSet<ObjectId>,
    budget: usize,
}

impl Walker<'_> {
    fn push(&mut self, detail: String) {
        self.findings.push(Finding {
            check: "pdfa-tounicode",
            clause: "6.2.10.7",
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
        let Some(to_unicode) = font.get(b"ToUnicode") else {
            return;
        };
        let Some(Object::Stream(stream)) = resolve(self.document, to_unicode) else {
            return;
        };
        let Ok(cmap) = self.document.decode_stream(&stream) else {
            return;
        };
        let name_text = String::from_utf8_lossy(name);
        for value in forbidden_values(&cmap) {
            self.push(format!(
                "font `/{name_text}` ToUnicode CMap maps a code to U+{value:04X}, which PDF/A-4 forbids (a value must be non-zero and not U+FEFF or U+FFFE)"
            ));
        }
    }
}

/// Run the PDF/A-4 ToUnicode clause; other parts have no such rule in their
/// level-B profiles.
pub(crate) fn tounicode_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part != b"4" {
        return Vec::new();
    }
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut walker = Walker {
        document,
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
