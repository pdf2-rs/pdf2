//! PDF/A inline image property clauses (ISO 19005-1 §6.2.4; ISO 19005-2/3
//! §6.2.8.1; ISO 19005-4 §6.2.7.1).
//!
//! An inline image's `/Interpolate` (`/I`) entry may not be true, and its
//! `/Intent` entry, when present, must be one of the four rendering intents
//! ISO 32000 defines. Page and Form XObject content streams are scanned with a
//! token budget and a visited-XObject set.

use pdf2::{Dictionary, Document, Object, ObjectId, Parser, Token};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_CONTENT_TOKENS: usize = 1_000_000;
const MAX_RESOURCE_DEPTH: usize = 16;
const MAX_RESOURCE_DICTIONARIES: usize = 1024;

fn clause(part: &[u8]) -> &'static str {
    match part {
        b"1" => "6.2.4",
        b"2" | b"3" => "6.2.8.1",
        _ => "6.2.7.1",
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

fn resolve_name(document: &Document, object: &Object) -> Option<Vec<u8>> {
    match resolve(document, object)? {
        Object::Name(name) => Some(name),
        _ => None,
    }
}

fn intent_ok(name: &[u8]) -> bool {
    matches!(
        name,
        b"RelativeColorimetric" | b"AbsoluteColorimetric" | b"Perceptual" | b"Saturation"
    )
}

fn check_inline(
    document: &Document,
    dict: &Dictionary,
    part: &[u8],
    findings: &mut Vec<Finding>,
    where_: &str,
) {
    let clause = clause(part);
    if let Some(interpolate) = dict.get(b"Interpolate")
        && matches!(resolve(document, interpolate), Some(Object::Boolean(true)))
    {
        findings.push(Finding {
            check: "pdfa-inline-image-props",
            clause,
            detail: format!(
                "{where_} inline image has /Interpolate true, which {} forbids",
                label(part)
            ),
        });
    }
    if let Some(intent) = dict.get(b"Intent") {
        let name = resolve_name(document, intent);
        if !name.as_deref().is_some_and(intent_ok) {
            let found = name.map_or_else(
                || "no name".to_owned(),
                |name| format!("/{}", String::from_utf8_lossy(&name)),
            );
            findings.push(Finding {
                check: "pdfa-inline-image-props",
                clause,
                detail: format!(
                    "{where_} inline image has /Intent {found}; {} permits only RelativeColorimetric, AbsoluteColorimetric, Perceptual or Saturation",
                    label(part)
                ),
            });
        }
    }
}

fn check_content(
    document: &Document,
    content: &[u8],
    part: &[u8],
    findings: &mut Vec<Finding>,
    where_: &str,
) {
    let mut parser = Parser::new(content);
    let mut tokens = 0_usize;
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
            Token::Keyword(keyword) if keyword == b"BI" => {
                if let Some((dict, _)) = crate::inspect_inline::read_inline_image(&mut parser) {
                    check_inline(document, &dict, part, findings, where_);
                } else {
                    break;
                }
            }
            _ => {}
        }
    }
}

struct Walker<'a> {
    document: &'a Document,
    part: &'a [u8],
    findings: Vec<Finding>,
    seen_xobjects: BTreeSet<ObjectId>,
    budget: usize,
}

impl Walker<'_> {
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
            if let Ok(content) = self.document.decode_stream(&stream) {
                check_content(
                    self.document,
                    &content,
                    self.part,
                    &mut self.findings,
                    &format!("Form XObject `/{}`", String::from_utf8_lossy(name)),
                );
            }
            if let Some(child) = stream
                .dict()
                .get(b"Resources")
                .and_then(|value| resolve_dict(self.document, value))
            {
                self.resources(&child, depth + 1);
            }
        }
    }
}

fn resolve_dict(document: &Document, object: &Object) -> Option<Dictionary> {
    match resolve(document, object)? {
        Object::Dictionary(dict) => Some(dict),
        _ => None,
    }
}

/// Run the inline-image property clauses for the PDF/A part named by `part`.
pub(crate) fn inline_props_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut walker = Walker {
        document,
        part,
        findings: Vec::new(),
        seen_xobjects: BTreeSet::new(),
        budget: MAX_RESOURCE_DICTIONARIES,
    };
    for (index, page) in pages.iter().enumerate() {
        if let Ok(content) = document.page_content(page) {
            check_content(
                document,
                &content,
                part,
                &mut walker.findings,
                &format!("page {index}"),
            );
        }
        if let Some(resources) = page.resources.as_ref() {
            walker.resources(resources, 0);
        }
    }
    walker.findings
}
