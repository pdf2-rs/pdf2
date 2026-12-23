//! PDF/A content-stream clauses: only defined operators (`pdfa-content-operator`)
//! and resources referenced by the stream must exist (`pdfa-content-resource`).
//!
//! ISO 19005-1 §6.2.10, ISO 19005-2/3 §6.2.2 and ISO 19005-4 §6.2.2 forbid
//! operators not defined in ISO 32000 even inside `BX`/`EX`, and require a
//! content stream that names resources to carry a Resources dictionary that
//! defines every named resource it references. Page content and Form XObject
//! content are scanned under a token budget, a visited-XObject set and a depth
//! cap, so a cyclic or enormous stream cannot hang validation.

use pdf2::{Dictionary, Document, Object, ObjectId, Parser, Token};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_CONTENT_TOKENS: usize = 1_000_000;
const MAX_RESOURCE_DEPTH: usize = 16;
const MAX_RESOURCE_DICTIONARIES: usize = 1024;

fn operator_clause(part: &[u8]) -> &'static str {
    if part == b"1" { "6.2.10" } else { "6.2.2" }
}

fn resource_clause(part: &[u8]) -> &'static str {
    if part == b"1" { "6.2.10" } else { "6.2.2" }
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

/// Whether `name` is a content-stream operator defined by ISO 32000.
fn defined_operator(name: &[u8]) -> bool {
    matches!(
        name,
        b"w" | b"J"
            | b"j"
            | b"M"
            | b"d"
            | b"ri"
            | b"i"
            | b"gs"
            | b"q"
            | b"Q"
            | b"cm"
            | b"m"
            | b"l"
            | b"c"
            | b"v"
            | b"y"
            | b"h"
            | b"re"
            | b"S"
            | b"s"
            | b"f"
            | b"F"
            | b"f*"
            | b"B"
            | b"B*"
            | b"b"
            | b"b*"
            | b"n"
            | b"W"
            | b"W*"
            | b"BT"
            | b"ET"
            | b"Tc"
            | b"Tw"
            | b"Tz"
            | b"TL"
            | b"Tf"
            | b"Tr"
            | b"Ts"
            | b"Td"
            | b"TD"
            | b"Tm"
            | b"T*"
            | b"Tj"
            | b"TJ"
            | b"'"
            | b"\""
            | b"d0"
            | b"d1"
            | b"CS"
            | b"cs"
            | b"SC"
            | b"SCN"
            | b"sc"
            | b"scn"
            | b"G"
            | b"g"
            | b"RG"
            | b"rg"
            | b"K"
            | b"k"
            | b"sh"
            | b"Do"
            | b"MP"
            | b"DP"
            | b"BMC"
            | b"BDC"
            | b"EMC"
            | b"BX"
            | b"EX"
            // Operands may be booleans or null inside a marked-content
            // property dictionary; they are not operators.
            | b"true"
            | b"false"
            | b"null"
    )
}

fn device_colour_space(name: &[u8]) -> bool {
    matches!(
        name,
        b"DeviceGray" | b"DeviceRGB" | b"DeviceCMYK" | b"Pattern"
    )
}

struct Walker<'a> {
    document: &'a Document,
    part: &'a [u8],
    findings: Vec<Finding>,
    seen_xobjects: BTreeSet<ObjectId>,
    reported_operators: BTreeSet<Vec<u8>>,
    budget: usize,
}

impl Walker<'_> {
    fn push(&mut self, check: &'static str, clause: &'static str, detail: String) {
        self.findings.push(Finding {
            check,
            clause,
            detail,
        });
    }

    fn scan_stream(&mut self, content: &[u8], resources: Option<&Dictionary>, where_: &str) {
        let mut parser = Parser::new(content);
        let mut tokens = 0_usize;
        let mut recent_names: Vec<Vec<u8>> = Vec::new();
        let mut container_depth = 0_usize;
        let mut reported_resources: BTreeSet<(Vec<u8>, Vec<u8>)> = BTreeSet::new();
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
                Token::Name(name) => {
                    if container_depth == 0 {
                        if recent_names.len() == 4 {
                            recent_names.remove(0);
                        }
                        recent_names.push(name);
                    }
                }
                Token::Keyword(keyword) => {
                    if keyword == b"BI" {
                        if !crate::inspect_inline::skip_inline_image(&mut parser) {
                            break;
                        }
                        recent_names.clear();
                        continue;
                    }
                    if container_depth == 0 && !defined_operator(&keyword) {
                        if self.reported_operators.insert(keyword.clone()) {
                            let operator = String::from_utf8_lossy(&keyword);
                            self.push(
                                "pdfa-content-operator",
                                operator_clause(self.part),
                                format!(
                                    "{where_} uses operator `{operator}`, which is not defined in ISO 32000; {} forbids undefined operators",
                                    label(self.part)
                                ),
                            );
                        }
                        recent_names.clear();
                        continue;
                    }
                    if container_depth == 0 && self.part != b"1" {
                        self.check_resource_use(
                            &keyword,
                            &recent_names,
                            resources,
                            where_,
                            &mut reported_resources,
                        );
                    }
                    recent_names.clear();
                }
                Token::ArrayStart | Token::DictionaryStart => {
                    container_depth += 1;
                }
                Token::ArrayEnd | Token::DictionaryEnd => {
                    container_depth = container_depth.saturating_sub(1);
                }
                Token::Integer(_) | Token::Real(_) | Token::String(_) => {}
            }
        }
    }

    fn check_resource_use(
        &mut self,
        operator: &[u8],
        names: &[Vec<u8>],
        resources: Option<&Dictionary>,
        where_: &str,
        reported: &mut BTreeSet<(Vec<u8>, Vec<u8>)>,
    ) {
        let category: &[u8] = match operator {
            b"Tf" => b"Font",
            b"Do" => b"XObject",
            b"gs" => b"ExtGState",
            b"sh" => b"Shading",
            b"cs" | b"CS" => b"ColorSpace",
            b"scn" | b"SCN" => b"Pattern",
            b"BDC" | b"DP" => b"Properties",
            _ => return,
        };
        let Some(name) = names.last() else {
            return;
        };
        if category == b"ColorSpace" && device_colour_space(name) {
            return;
        }
        if matches!(operator, b"BDC" | b"DP") && names.len() < 2 {
            return;
        }
        if !reported.insert((category.to_vec(), name.clone())) {
            return;
        }
        let Some(resources) = resources else {
            let resource = String::from_utf8_lossy(name);
            let category_text = String::from_utf8_lossy(category);
            self.push(
                "pdfa-content-resource",
                resource_clause(self.part),
                format!(
                    "{where_} references resource `/{resource}` in /{category_text} through `{}` but has no Resources dictionary",
                    String::from_utf8_lossy(operator)
                ),
            );
            return;
        };
        let present = resources
            .get(category)
            .and_then(|value| resolve_dict(self.document, value))
            .is_some_and(|dict| dict.get(name).is_some());
        if !present {
            let resource = String::from_utf8_lossy(name);
            let category_text = String::from_utf8_lossy(category);
            self.push(
                "pdfa-content-resource",
                resource_clause(self.part),
                format!(
                    "{where_} references resource `/{resource}` in /{category_text} through `{}` but its Resources dictionary has no /{category_text} entry for it",
                    String::from_utf8_lossy(operator)
                ),
            );
        }
    }

    fn walk_resources(&mut self, resources: &Dictionary, depth: usize) {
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
            let label_name = String::from_utf8_lossy(name).into_owned();
            let child = stream
                .dict()
                .get(b"Resources")
                .and_then(|value| resolve_dict(self.document, value))
                .unwrap_or_else(|| resources.clone());
            if let Ok(content) = self.document.decode_stream(&stream) {
                self.scan_stream(
                    &content,
                    Some(&child),
                    &format!("Form XObject `/{label_name}`"),
                );
            }
            self.walk_resources(&child, depth + 1);
        }
    }
}

/// Run the content-operator and content-resource clauses for the PDF/A part
/// named by `part`.
pub(crate) fn content_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut walker = Walker {
        document,
        part,
        findings: Vec::new(),
        seen_xobjects: BTreeSet::new(),
        reported_operators: BTreeSet::new(),
        budget: MAX_RESOURCE_DICTIONARIES,
    };
    for (index, page) in pages.iter().enumerate() {
        if let Ok(content) = document.page_content(page) {
            walker.scan_stream(&content, page.resources.as_ref(), &format!("page {index}"));
        }
        if let Some(resources) = page.resources.as_ref() {
            walker.walk_resources(resources, 0);
        }
    }
    walker.findings
}
