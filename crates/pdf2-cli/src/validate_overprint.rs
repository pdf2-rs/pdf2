//! PDF/A overprint-mode clause with ICCBased CMYK colour spaces (ISO 19005-2/3
//! §6.2.4.2-2; ISO 19005-4 §6.2.4.2-2).
//!
//! Overprint mode `/OPM 1` shall not be used while an ICCBased CMYK colour
//! space is the current fill colour and fill overprinting is enabled, or the
//! current stroke colour and stroke overprinting is enabled. Content streams
//! are scanned under a token budget and Form XObject resources with a visited
//! set and depth cap.

use pdf2::{Dictionary, Document, Object, ObjectId, Parser, Token};
use std::collections::{BTreeMap, BTreeSet};

use crate::validate::Finding;

const MAX_CONTENT_TOKENS: usize = 1_000_000;
const MAX_RESOURCE_DEPTH: usize = 16;
const MAX_RESOURCE_DICTIONARIES: usize = 1024;
const MAX_SPACES: usize = 256;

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

fn resolve_int(document: &Document, object: &Object) -> Option<i64> {
    resolve(document, object)?.as_integer()
}

fn resolve_bool(document: &Document, object: &Object) -> Option<bool> {
    match resolve(document, object)? {
        Object::Boolean(value) => Some(value),
        _ => None,
    }
}

fn space_is_icc_cmyk(document: &Document, value: &Object) -> bool {
    let Some(Object::Array(items)) = resolve(document, value) else {
        return false;
    };
    let first = items.first().and_then(|item| resolve_name(document, item));
    if first.as_deref() != Some(b"ICCBased") {
        return false;
    }
    let Some(profile) = items.get(1).and_then(|item| resolve(document, item)) else {
        return false;
    };
    let Object::Stream(stream) = profile else {
        return false;
    };
    stream
        .dict()
        .get(b"N")
        .and_then(|value| resolve_int(document, value))
        == Some(4)
}

fn colour_spaces(document: &Document, resources: Option<&Dictionary>) -> BTreeMap<Vec<u8>, bool> {
    let mut map = BTreeMap::new();
    let Some(spaces) = resources
        .and_then(|resources| resources.get(b"ColorSpace"))
        .and_then(|value| resolve_dict(document, value))
    else {
        return map;
    };
    for (name, value) in spaces.iter().take(MAX_SPACES) {
        map.insert(name.to_vec(), space_is_icc_cmyk(document, value));
    }
    map
}

#[derive(Clone, Copy, Default)]
struct State {
    overprint_fill: bool,
    overprint_stroke: bool,
    opm_one: bool,
    fill_icc_cmyk: bool,
    stroke_icc_cmyk: bool,
}

fn apply_extgstate(document: &Document, state: &mut State, value: &Object) {
    let Some(dict) = resolve_dict(document, value) else {
        return;
    };
    if let Some(opm) = dict
        .get(b"OPM")
        .and_then(|value| resolve_int(document, value))
    {
        state.opm_one = opm == 1;
    }
    if let Some(value) = dict.get(b"op")
        && let Some(enabled) = resolve_bool(document, value)
    {
        state.overprint_fill = enabled;
    }
    if let Some(value) = dict.get(b"OP")
        && let Some(enabled) = resolve_bool(document, value)
    {
        state.overprint_stroke = enabled;
    }
}

struct Scanner<'a> {
    document: &'a Document,
    part: &'a [u8],
    findings: Vec<Finding>,
    seen_xobjects: BTreeSet<ObjectId>,
    budget: usize,
}

impl Scanner<'_> {
    fn push(&mut self, detail: String) {
        self.findings.push(Finding {
            check: "pdfa-overprint",
            clause: "6.2.4.2",
            detail,
        });
    }

    fn report(
        &mut self,
        state: &State,
        where_: &str,
        fill_reported: &mut bool,
        stroke_reported: &mut bool,
    ) {
        if state.opm_one && state.overprint_fill && state.fill_icc_cmyk && !*fill_reported {
            *fill_reported = true;
            self.push(format!(
                "{where_} sets overprint mode /OPM 1 with an ICCBased CMYK fill colour while fill overprinting is enabled; PDF/A-2/3/4 forbids it"
            ));
        }
        if state.opm_one && state.overprint_stroke && state.stroke_icc_cmyk && !*stroke_reported {
            *stroke_reported = true;
            self.push(format!(
                "{where_} sets overprint mode /OPM 1 with an ICCBased CMYK stroke colour while stroke overprinting is enabled; PDF/A-2/3/4 forbids it"
            ));
        }
    }

    fn scan_stream(&mut self, content: &[u8], resources: Option<&Dictionary>, where_: &str) {
        if self.part == b"1" {
            return;
        }
        let spaces = colour_spaces(self.document, resources);
        let extgstate = resources
            .and_then(|resources| resources.get(b"ExtGState"))
            .and_then(|value| resolve_dict(self.document, value));
        let mut parser = Parser::new(content);
        let mut tokens = 0_usize;
        let mut recent_name: Option<Vec<u8>> = None;
        let mut container_depth = 0_usize;
        let mut state = State::default();
        let mut stack: Vec<State> = Vec::new();
        let mut fill_reported = false;
        let mut stroke_reported = false;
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
                        recent_name = Some(name);
                    }
                }
                Token::ArrayStart | Token::DictionaryStart => container_depth += 1,
                Token::ArrayEnd | Token::DictionaryEnd => {
                    container_depth = container_depth.saturating_sub(1);
                }
                Token::Keyword(keyword) => {
                    if container_depth > 0 {
                        recent_name = None;
                        continue;
                    }
                    match keyword.as_slice() {
                        b"BI" => {
                            if !crate::inspect_inline::skip_inline_image(&mut parser) {
                                break;
                            }
                        }
                        b"q" => stack.push(state),
                        b"Q" => {
                            if let Some(previous) = stack.pop() {
                                state = previous;
                            }
                        }
                        b"gs" => {
                            if let Some(name) = recent_name.take()
                                && let Some(entry) =
                                    extgstate.as_ref().and_then(|dict| dict.get(&name))
                            {
                                apply_extgstate(self.document, &mut state, entry);
                            }
                        }
                        b"cs" => {
                            if let Some(name) = recent_name.take() {
                                state.fill_icc_cmyk = spaces.get(&name).copied().unwrap_or(false);
                            }
                        }
                        b"CS" => {
                            if let Some(name) = recent_name.take() {
                                state.stroke_icc_cmyk = spaces.get(&name).copied().unwrap_or(false);
                            }
                        }
                        b"g" | b"rg" | b"k" => state.fill_icc_cmyk = false,
                        b"G" | b"RG" | b"K" => state.stroke_icc_cmyk = false,
                        _ => {}
                    }
                    self.report(&state, where_, &mut fill_reported, &mut stroke_reported);
                    recent_name = None;
                }
                _ => {}
            }
        }
    }

    fn resources(&mut self, resources: &Dictionary, content: Option<&[u8]>, depth: usize) {
        if depth > MAX_RESOURCE_DEPTH || self.budget == 0 {
            return;
        }
        self.budget -= 1;
        if let Some(content) = content {
            self.scan_stream(content, Some(resources), "page content");
        }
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
                .and_then(|value| resolve_dict(self.document, value));
            let Ok(content) = self.document.decode_stream(&stream) else {
                continue;
            };
            let label = format!(
                "Form XObject `/{name}`",
                name = String::from_utf8_lossy(name)
            );
            if let Some(child) = child.as_ref() {
                self.budget = self.budget.saturating_sub(1);
                self.scan_stream(&content, Some(child), &label);
                self.resources(child, None, depth + 1);
            } else {
                self.scan_stream(&content, None, &label);
            }
        }
    }
}

/// Run the overprint-mode clause for PDF/A-2/3/4.
pub(crate) fn overprint_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part == b"1" {
        return Vec::new();
    }
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut scanner = Scanner {
        document,
        part,
        findings: Vec::new(),
        seen_xobjects: BTreeSet::new(),
        budget: MAX_RESOURCE_DICTIONARIES,
    };
    for page in &pages {
        let Ok(content) = document.page_content(page) else {
            continue;
        };
        match page.resources.as_ref() {
            Some(resources) => scanner.resources(resources, Some(&content), 0),
            None => scanner.scan_stream(&content, None, "page content"),
        }
    }
    scanner.findings
}
