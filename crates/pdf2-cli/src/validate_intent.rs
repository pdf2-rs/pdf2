//! PDF/A rendering-intent clauses (ISO 19005-1 §6.2.9; ISO 19005-2/3 §6.2.6).
//!
//! A rendering intent specified by the content-stream `ri` operator, an image
//! `/Intent` entry or an ExtGState `/RI` entry shall be one of the four names
//! defined by ISO 32000. Content scanning is bounded by a token budget and the
//! resource walk follows Form XObject resources with visited sets and caps.

use pdf2::{Dictionary, Document, Object, ObjectId, Parser, Token};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_CONTENT_TOKENS: usize = 1_000_000;
const MAX_RESOURCE_DEPTH: usize = 16;
const MAX_RESOURCE_DICTIONARIES: usize = 1024;

fn clause(part: &[u8]) -> &'static str {
    if part == b"1" { "6.2.9" } else { "6.2.6" }
}

fn label(part: &[u8]) -> &'static str {
    match part {
        b"1" => "PDF/A-1",
        b"2" => "PDF/A-2",
        _ => "PDF/A-3",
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

fn intent_ok(name: &[u8]) -> bool {
    matches!(
        name,
        b"RelativeColorimetric" | b"AbsoluteColorimetric" | b"Perceptual" | b"Saturation"
    )
}

fn push_invalid(findings: &mut Vec<Finding>, part: &[u8], where_: &str, name: Option<&[u8]>) {
    let found = name.map_or_else(
        || "no name operand".to_owned(),
        |name| format!("/{}", String::from_utf8_lossy(name)),
    );
    findings.push(Finding {
        check: "pdfa-rendering-intent",
        clause: clause(part),
        detail: format!(
            "{where_} uses rendering intent {found}; {} permits only RelativeColorimetric, AbsoluteColorimetric, Perceptual or Saturation",
            label(part)
        ),
    });
}

fn check_content(content: &[u8], findings: &mut Vec<Finding>, part: &[u8], where_: &str) {
    let mut parser = Parser::new(content);
    let mut last_name: Option<Vec<u8>> = None;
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
            Token::Name(name) => last_name = Some(name),
            Token::Keyword(keyword) => {
                match keyword.as_slice() {
                    b"BI" => {
                        if !crate::inspect_inline::skip_inline_image(&mut parser) {
                            break;
                        }
                    }
                    b"ri" => {
                        let value = last_name.as_deref();
                        if !value.is_some_and(intent_ok) {
                            push_invalid(findings, part, &format!("{where_} `ri` operator"), value);
                        }
                    }
                    _ => {}
                }
                last_name = None;
            }
            _ => last_name = None,
        }
    }
}

struct Checker<'a> {
    document: &'a Document,
    part: &'a [u8],
    findings: Vec<Finding>,
    seen_xobjects: BTreeSet<ObjectId>,
    seen_extgstate: BTreeSet<ObjectId>,
    budget: usize,
}

impl Checker<'_> {
    fn resources(&mut self, resources: &Dictionary, depth: usize) {
        if depth > MAX_RESOURCE_DEPTH || self.budget == 0 {
            return;
        }
        self.budget -= 1;
        if let Some(extgstate) = resources
            .get(b"ExtGState")
            .and_then(|value| resolve_dict(self.document, value))
        {
            for (name, value) in extgstate.iter() {
                if let Object::Reference(id) = value
                    && !self.seen_extgstate.insert(*id)
                {
                    continue;
                }
                let Some(dict) = resolve_dict(self.document, value) else {
                    continue;
                };
                if let Some(intent) = dict.get(b"RI") {
                    let value = resolve_name(self.document, intent);
                    if !value.as_deref().is_some_and(intent_ok) {
                        push_invalid(
                            &mut self.findings,
                            self.part,
                            &format!("ExtGState `/{}/RI`", String::from_utf8_lossy(name)),
                            value.as_deref(),
                        );
                    }
                }
            }
        }
        if let Some(xobjects) = resources
            .get(b"XObject")
            .and_then(|value| resolve_dict(self.document, value))
        {
            for (name, value) in xobjects.iter() {
                if self.budget == 0 {
                    break;
                }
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
                match subtype.as_deref() {
                    Some(b"Image") => {
                        if let Some(intent) = stream.dict().get(b"Intent") {
                            let value = resolve_name(self.document, intent);
                            if !value.as_deref().is_some_and(intent_ok) {
                                push_invalid(
                                    &mut self.findings,
                                    self.part,
                                    &format!(
                                        "Image XObject `/{}/Intent`",
                                        String::from_utf8_lossy(name)
                                    ),
                                    value.as_deref(),
                                );
                            }
                        }
                    }
                    Some(b"Form") => {
                        if let Ok(content) = self.document.decode_stream(&stream) {
                            check_content(
                                &content,
                                &mut self.findings,
                                self.part,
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
                    _ => {}
                }
            }
        }
    }
}

/// Run the rendering-intent clause for the PDF/A part named by `part`.
pub(crate) fn rendering_intent_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part == b"4" {
        return Vec::new();
    }
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut checker = Checker {
        document,
        part,
        findings: Vec::new(),
        seen_xobjects: BTreeSet::new(),
        seen_extgstate: BTreeSet::new(),
        budget: MAX_RESOURCE_DICTIONARIES,
    };
    for (index, page) in pages.iter().enumerate() {
        if let Ok(content) = document.page_content(page) {
            check_content(
                &content,
                &mut checker.findings,
                part,
                &format!("page {index}"),
            );
        }
        if let Some(resources) = page.resources.as_ref() {
            checker.resources(resources, 0);
        }
    }
    checker.findings
}
