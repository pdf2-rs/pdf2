//! PDF/A inline image dictionary clauses (ISO 19005-2/3 §6.1.10; ISO 19005-4
//! §6.1.9).
//!
//! An inline image filter shall be one of the ISO 32000-1 Table 6 filters
//! other than LZWDecode, Crypt, JBIG2Decode and JPXDecode (in full or
//! abbreviated form); PDF/A-4 also requires the `/L` key to equal the length
//! of the data as it appears in the stream. Content is scanned from pages and
//! Form XObjects under a token budget, a visited-XObject set and a depth cap.

use pdf2::{Dictionary, Document, Object, ObjectId, Parser, Token};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_CONTENT_TOKENS: usize = 1_000_000;
const MAX_RESOURCE_DEPTH: usize = 16;
const MAX_RESOURCE_DICTIONARIES: usize = 1024;

fn clause(part: &[u8]) -> &'static str {
    if part == b"4" { "6.1.9" } else { "6.1.10" }
}

fn label(part: &[u8]) -> &'static str {
    match part {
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

fn allowed_filter(name: &[u8]) -> bool {
    matches!(
        name,
        b"ASCIIHexDecode"
            | b"ASCII85Decode"
            | b"FlateDecode"
            | b"RunLengthDecode"
            | b"CCITTFaxDecode"
            | b"DCTDecode"
            | b"AHx"
            | b"A85"
            | b"Fl"
            | b"RL"
            | b"CCF"
            | b"DCT"
    )
}

struct Walker<'a> {
    document: &'a Document,
    part: &'a [u8],
    findings: Vec<Finding>,
    seen_xobjects: BTreeSet<ObjectId>,
    budget: usize,
}

impl Walker<'_> {
    fn push(&mut self, detail: String) {
        self.findings.push(Finding {
            check: "pdfa-inline-image",
            clause: clause(self.part),
            detail,
        });
    }

    fn check_inline(&mut self, dict: &Dictionary, data_len: usize, where_: &str) {
        if let Some(filter) = dict.get(b"Filter") {
            match resolve(self.document, filter) {
                Some(Object::Name(name)) => {
                    if !allowed_filter(&name) {
                        self.push(format!(
                            "inline image in {where_} uses filter /{}, which {} forbids",
                            String::from_utf8_lossy(&name),
                            label(self.part)
                        ));
                    }
                }
                Some(Object::Array(items)) => {
                    for item in &items {
                        match resolve(self.document, item) {
                            Some(Object::Name(name)) => {
                                if !allowed_filter(&name) {
                                    self.push(format!(
                                        "inline image in {where_} uses filter /{}, which {} forbids",
                                        String::from_utf8_lossy(&name),
                                        label(self.part)
                                    ));
                                }
                            }
                            _ => self.push(format!(
                                "inline image in {where_} has a /Filter array with an entry that is not a name"
                            )),
                        }
                    }
                }
                _ => self.push(format!(
                    "inline image in {where_} has a /Filter that is not a name or an array of names"
                )),
            }
        }
        if self.part == b"4" {
            match dict.get(b"Length") {
                None => self.push(format!(
                    "inline image in {where_} has no /L length entry, which PDF/A-4 requires"
                )),
                Some(value) => match resolve(self.document, value)
                    .and_then(|value| value.as_integer())
                {
                    Some(length)
                        if length >= 0 && usize::try_from(length).ok() == Some(data_len) => {}
                    Some(length) => self.push(format!(
                        "inline image in {where_} has /L {length} but its data is {data_len} bytes"
                    )),
                    None => self.push(format!(
                        "inline image in {where_} has a /L that is not an integer"
                    )),
                },
            }
        }
    }

    fn content(&mut self, content: &[u8], where_: &str) {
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
                    let Some((dict, data_len)) =
                        crate::inspect_inline::read_inline_image(&mut parser)
                    else {
                        break;
                    };
                    self.check_inline(&dict, data_len, where_);
                }
                _ => {}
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
            .and_then(|value| resolve(self.document, value))
            .and_then(|value| match value {
                Object::Dictionary(dict) => Some(dict),
                _ => None,
            })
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
                self.content(
                    &content,
                    &format!("Form XObject `/{}`", String::from_utf8_lossy(name)),
                );
            }
            if let Some(child) = stream
                .dict()
                .get(b"Resources")
                .and_then(|value| resolve(self.document, value))
                .and_then(|value| match value {
                    Object::Dictionary(dict) => Some(dict),
                    _ => None,
                })
            {
                self.resources(&child, depth + 1);
            }
        }
    }
}

/// Run the inline image dictionary clauses for the PDF/A part named by `part`
/// (PDF/A-2/3/4; PDF/A-1 has no inline-image dictionary clause here).
pub(crate) fn inline_image_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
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
        budget: MAX_RESOURCE_DICTIONARIES,
    };
    for (index, page) in pages.iter().enumerate() {
        if let Ok(content) = document.page_content(page) {
            walker.content(&content, &format!("page {index}"));
        }
        if let Some(resources) = page.resources.as_ref() {
            walker.resources(resources, 0);
        }
    }
    walker.findings
}
