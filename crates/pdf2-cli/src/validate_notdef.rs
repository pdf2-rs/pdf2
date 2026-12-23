//! PDF/A `.notdef` glyph clause (ISO 19005-2/3 §6.2.11.8; ISO 19005-4
//! §6.2.10.9).
//!
//! A PDF/A-2, PDF/A-3 or PDF/A-4 document shall not reference the `.notdef`
//! glyph from any text-showing operator, regardless of the text rendering
//! mode. The check tracks the selected font and the strings shown by `Tj`,
//! `TJ`, `'` and `"`: a simple font's `/Encoding /Differences` array maps
//! character codes to glyph names, and a code mapped to `.notdef` is a
//! finding. Page and Form XObject content streams are scanned with a visited
//! set, depth cap and resource budget.

use pdf2::{Dictionary, Document, Object, ObjectId, Parser, Token};
use std::collections::{BTreeMap, BTreeSet};

use crate::validate::Finding;

const MAX_RESOURCE_DEPTH: usize = 16;
const MAX_RESOURCE_DICTIONARIES: usize = 1024;
const MAX_CONTENT_TOKENS: usize = 1_000_000;

fn clause(part: &[u8]) -> &'static str {
    if part == b"4" { "6.2.10.9" } else { "6.2.11.8" }
}

fn label(part: &[u8]) -> &'static str {
    match part {
        b"4" => "PDF/A-4",
        b"3" => "PDF/A-3",
        _ => "PDF/A-2",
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

/// The glyph-name map of a simple font's `/Encoding /Differences` array.
fn differences(document: &Document, font: &Dictionary) -> BTreeMap<usize, Vec<u8>> {
    let mut map = BTreeMap::new();
    let Some(encoding) = font
        .get(b"Encoding")
        .and_then(|value| resolve_dict(document, value))
    else {
        return map;
    };
    let Some(Object::Array(items)) = encoding
        .get(b"Differences")
        .and_then(|value| resolve(document, value))
    else {
        return map;
    };
    let mut code = 0_usize;
    for item in &items {
        match resolve(document, item) {
            Some(Object::Integer(value)) if value >= 0 => code = value as usize,
            Some(Object::Name(name)) => {
                map.insert(code, name);
                code = code.saturating_add(1);
            }
            _ => {}
        }
    }
    map
}

struct Walker<'a> {
    document: &'a Document,
    part: &'a [u8],
    findings: Vec<Finding>,
    seen_xobjects: BTreeSet<ObjectId>,
    reported: BTreeSet<(Vec<u8>, usize)>,
    budget: usize,
}

impl Walker<'_> {
    fn scan_stream(&mut self, content: &[u8], resources: Option<&Dictionary>, where_: &str) {
        let mut parser = Parser::new(content);
        let mut tokens = 0_usize;
        let mut current_font: Option<Vec<u8>> = None;
        let mut pending_name: Option<Vec<u8>> = None;
        let mut strings: Vec<Vec<u8>> = Vec::new();
        loop {
            if tokens >= MAX_CONTENT_TOKENS {
                break;
            }
            tokens += 1;
            let Ok(token) = parser.next_token() else {
                break;
            };
            match token {
                Token::Eof => break,
                Token::Name(name) => pending_name = Some(name),
                Token::String(text) => strings.push(text.into_bytes()),
                Token::Keyword(keyword) => {
                    if keyword == b"BI" {
                        if !crate::inspect_inline::skip_inline_image(&mut parser) {
                            break;
                        }
                        pending_name = None;
                        strings.clear();
                        continue;
                    }
                    match keyword.as_slice() {
                        b"Tf" => current_font = pending_name.take(),
                        b"Tj" | b"TJ" | b"'" | b"\"" => {
                            if let Some(font_name) = &current_font {
                                let font_value = resources
                                    .and_then(|resources| resources.get(b"Font"))
                                    .and_then(|value| resolve_dict(self.document, value))
                                    .and_then(|fonts| fonts.get(font_name).cloned());
                                let font = font_value
                                    .and_then(|value| resolve_dict(self.document, &value));
                                if let Some(font) = font {
                                    self.check_strings(&font, font_name, &strings, where_);
                                }
                            }
                        }
                        _ => {}
                    }
                    pending_name = None;
                    strings.clear();
                }
                _ => {}
            }
        }
    }

    fn check_strings(
        &mut self,
        font: &Dictionary,
        font_name: &[u8],
        strings: &[Vec<u8>],
        where_: &str,
    ) {
        let subtype = font
            .get(b"Subtype")
            .and_then(|value| resolve_name(self.document, value));
        if matches!(
            subtype.as_deref(),
            Some(b"Type0" | b"CIDFontType0" | b"CIDFontType2")
        ) {
            return;
        }
        let map = differences(self.document, font);
        if map.is_empty() {
            return;
        }
        for string in strings {
            for &byte in string {
                let code = byte as usize;
                if map.get(&code).is_some_and(|name| name == b".notdef")
                    && self.reported.insert((font_name.to_vec(), code))
                {
                    self.findings.push(Finding {
                        check: "pdfa-notdef",
                        clause: clause(self.part),
                        detail: format!(
                            "{where_} shows character code {code} with font `/{name}`, which maps it to the .notdef glyph; {} forbids referencing .notdef from a text-showing operator",
                            label(self.part),
                            name = String::from_utf8_lossy(font_name)
                        ),
                    });
                }
            }
        }
    }

    fn resources(&mut self, resources: &Dictionary, depth: usize) {
        if depth > MAX_RESOURCE_DEPTH || self.budget == 0 {
            return;
        }
        self.budget -= 1;
        let Some(xobjects) = resources
            .get(b"XObject")
            .and_then(|value| resolve_dict(self.document, value))
        else {
            return;
        };
        for (name, value) in xobjects.iter() {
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
            if subtype.as_deref() != Some(b"Form") {
                continue;
            }
            let child = stream
                .dict()
                .get(b"Resources")
                .and_then(|value| resolve_dict(self.document, value))
                .unwrap_or_else(|| resources.clone());
            if let Ok(content) = self.document.decode_stream(&stream) {
                self.scan_stream(
                    &content,
                    Some(&child),
                    &format!(
                        "Form XObject `/{name}`",
                        name = String::from_utf8_lossy(name)
                    ),
                );
            }
            self.resources(&child, depth + 1);
        }
    }
}

/// Run the `.notdef` glyph clause for PDF/A-2, PDF/A-3 and PDF/A-4.
pub(crate) fn notdef_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part == b"1" {
        return Vec::new();
    }
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut walker = Walker {
        document,
        part,
        findings: Vec::new(),
        seen_xobjects: BTreeSet::new(),
        reported: BTreeSet::new(),
        budget: MAX_RESOURCE_DICTIONARIES,
    };
    for (index, page) in pages.iter().enumerate() {
        if let Ok(content) = document.page_content(page) {
            walker.scan_stream(&content, page.resources.as_ref(), &format!("page {index}"));
        }
        if let Some(resources) = page.resources.as_ref() {
            walker.resources(resources, 0);
        }
    }
    walker.findings
}
