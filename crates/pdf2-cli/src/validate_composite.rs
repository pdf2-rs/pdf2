//! PDF/A composite font clauses: CIDSystemInfo consistency, CMap embedding and
//! WMode agreement, and Type 2 CIDFont `/CIDToGIDMap` (ISO 19005-1
//! §6.3.3.1–§6.3.3.3; ISO 19005-2/3 §6.2.11.3.1–§6.2.11.3.3; ISO 19005-4
//! §6.2.10.3.1–§6.2.10.3.3).
//!
//! Fonts are reached from page and Form XObject resources with a visited set
//! and a resource budget; CMap content scanning is bounded and its WMode
//! declaration is read from the first [`MAX_CMAP_SCAN`] bytes. PDF/A-4's
//! `/CIDToGIDMap` clause is reported by `pdfa-cidmap` in `validate_fonts.rs`.

use pdf2::{Dictionary, Document, Object, ObjectId};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_RESOURCE_DEPTH: usize = 16;
const MAX_RESOURCE_DICTIONARIES: usize = 1024;
const MAX_DESCENDANTS: usize = 64;
const MAX_CMAP_SCAN: usize = 65_536;

/// Predefined CMap names ISO 32000-1 Table 118 permits without embedding;
/// PDF/A-1 permits only Identity-H and Identity-V.
const PREDEFINED_CMAPS: &[&[u8]] = &[
    b"GB-EUC-H",
    b"GB-EUC-V",
    b"GBpc-EUC-H",
    b"GBpc-EUC-V",
    b"GBK-EUC-H",
    b"GBK-EUC-V",
    b"GBKp-EUC-H",
    b"GBKp-EUC-V",
    b"GBK2K-H",
    b"GBK2K-V",
    b"UniGB-UCS2-H",
    b"UniGB-UCS2-V",
    b"UniGB-UTF16-H",
    b"UniGB-UTF16-V",
    b"B5pc-H",
    b"B5pc-V",
    b"HKscs-B5-H",
    b"HKscs-B5-V",
    b"ETen-B5-H",
    b"ETen-B5-V",
    b"ETenms-B5-H",
    b"ETenms-B5-V",
    b"CNS-EUC-H",
    b"CNS-EUC-V",
    b"UniCNS-UCS2-H",
    b"UniCNS-UCS2-V",
    b"UniCNS-UTF16-H",
    b"UniCNS-UTF16-V",
    b"83pv-RKSJ-H",
    b"90ms-RKSJ-H",
    b"90ms-RKSJ-V",
    b"90msp-RKSJ-H",
    b"90msp-RKSJ-V",
    b"90pv-RKSJ-H",
    b"Add-RKSJ-H",
    b"Add-RKSJ-V",
    b"EUC-H",
    b"EUC-V",
    b"Ext-RKSJ-H",
    b"Ext-RKSJ-V",
    b"H",
    b"V",
    b"UniJIS-UCS2-H",
    b"UniJIS-UCS2-V",
    b"UniJIS-UCS2-HW-H",
    b"UniJIS-UCS2-HW-V",
    b"UniJIS-UTF16-H",
    b"UniJIS-UTF16-V",
    b"KSC-EUC-H",
    b"KSC-EUC-V",
    b"KSCms-UHC-H",
    b"KSCms-UHC-V",
    b"KSCms-UHC-HW-H",
    b"KSCms-UHC-HW-V",
    b"KSCpc-EUC-H",
    b"UniKS-UCS2-H",
    b"UniKS-UCS2-V",
    b"UniKS-UTF16-H",
    b"UniKS-UTF16-V",
];

fn clause_general(part: &[u8]) -> &'static str {
    match part {
        b"1" => "6.3.3.1",
        b"2" | b"3" => "6.2.11.3.1",
        _ => "6.2.10.3.1",
    }
}

fn clause_cid(part: &[u8]) -> &'static str {
    match part {
        b"1" => "6.3.3.2",
        b"2" | b"3" => "6.2.11.3.2",
        _ => "6.2.10.3.2",
    }
}

fn clause_cmap(part: &[u8]) -> &'static str {
    match part {
        b"1" => "6.3.3.3",
        b"2" | b"3" => "6.2.11.3.3",
        _ => "6.2.10.3.3",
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

fn resolve_bytes(document: &Document, object: &Object) -> Option<Vec<u8>> {
    match resolve(document, object)? {
        Object::String(text) => Some(text.into_bytes()),
        Object::Name(name) => Some(name),
        _ => None,
    }
}

fn allowed_predefined(part: &[u8], name: &[u8]) -> bool {
    if matches!(name, b"Identity-H" | b"Identity-V") {
        return true;
    }
    part != b"1" && PREDEFINED_CMAPS.contains(&name)
}

fn descriptor_has_program(document: &Document, font: &Dictionary) -> bool {
    let Some(descriptor) = font
        .get(b"FontDescriptor")
        .and_then(|value| resolve_dict(document, value))
    else {
        return false;
    };
    for key in [&b"FontFile"[..], b"FontFile2", b"FontFile3"] {
        if let Some(value) = descriptor.get(key)
            && matches!(resolve(document, value), Some(Object::Stream(_)))
        {
            return true;
        }
    }
    false
}

fn find_subsequence(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// The integer declared by the first `/WMode <n> def` in a CMap stream, from
/// the first [`MAX_CMAP_SCAN`] bytes.
fn wmode_in_stream(content: &[u8]) -> Option<i64> {
    let bytes = &content[..content.len().min(MAX_CMAP_SCAN)];
    let mut cursor = 0;
    while let Some(found) = find_subsequence(&bytes[cursor..], b"/WMode") {
        let start = cursor + found;
        cursor = start + b"/WMode".len();
        let mut index = cursor;
        if !bytes.get(index).is_some_and(|byte| {
            pdf2::lexer::is_whitespace(*byte) || pdf2::lexer::is_delimiter(*byte)
        }) {
            continue;
        }
        while index < bytes.len() && pdf2::lexer::is_whitespace(bytes[index]) {
            index += 1;
        }
        let negative = bytes.get(index) == Some(&b'-');
        if negative {
            index += 1;
        }
        let digits_start = index;
        let mut value = 0_i64;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            value = value
                .checked_mul(10)
                .and_then(|value| value.checked_add(i64::from(bytes[index] - b'0')))?;
            index += 1;
            if index - digits_start > 9 {
                return None;
            }
        }
        if index == digits_start {
            continue;
        }
        let boundary = bytes.get(index).is_none_or(|byte| {
            pdf2::lexer::is_whitespace(*byte) || pdf2::lexer::is_delimiter(*byte)
        });
        if !boundary {
            continue;
        }
        return Some(if negative { -value } else { value });
    }
    None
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
    fn push(&mut self, clause: &'static str, detail: String) {
        self.findings.push(Finding {
            check: "pdfa-composite-font",
            clause,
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
        if subtype.as_deref() != Some(b"Type0") {
            return;
        }
        let name_text = String::from_utf8_lossy(name);
        let descendants: Vec<Dictionary> = font
            .get(b"DescendantFonts")
            .and_then(|value| resolve(self.document, value))
            .map(|value| match value {
                Object::Array(items) => items
                    .iter()
                    .take(MAX_DESCENDANTS)
                    .filter_map(|item| resolve_dict(self.document, item))
                    .collect(),
                _ => Vec::new(),
            })
            .unwrap_or_default();
        self.encoding(font, &name_text, &descendants);
        if self.part != b"4" {
            self.cid_to_gid_map(&name_text, &descendants);
        }
    }

    fn encoding(&mut self, font: &Dictionary, name: &str, descendants: &[Dictionary]) {
        let Some(encoding) = font.get(b"Encoding") else {
            return;
        };
        match resolve(self.document, encoding) {
            Some(Object::Name(cmap)) => {
                if !allowed_predefined(self.part, &cmap) {
                    let cmap = String::from_utf8_lossy(&cmap);
                    let detail = if self.part == b"1" {
                        format!(
                            "composite font `/{name}` uses non-embedded CMap /{cmap}; PDF/A-1 requires every CMap except Identity-H and Identity-V to be embedded"
                        )
                    } else {
                        format!(
                            "composite font `/{name}` uses CMap /{cmap}, which is neither embedded nor one of the predefined CMaps {} permits",
                            label(self.part)
                        )
                    };
                    self.push(clause_cmap(self.part), detail);
                }
            }
            Some(Object::Stream(stream)) => {
                self.embedded_cmap(name, &stream, descendants);
            }
            _ => {}
        }
    }

    fn embedded_cmap(
        &mut self,
        font_name: &str,
        stream: &pdf2::Stream,
        descendants: &[Dictionary],
    ) {
        let dict = stream.dict();
        let dict_wmode = dict
            .get(b"WMode")
            .and_then(|value| resolve(self.document, value))
            .and_then(|value| value.as_integer())
            .unwrap_or(0);
        let decoded = self.document.decode_stream(stream).ok();
        if let Some(content) = &decoded {
            let content_wmode = wmode_in_stream(content).unwrap_or(0);
            if content_wmode != dict_wmode {
                self.push(
                    clause_cmap(self.part),
                    format!(
                        "embedded CMap for composite font `/{font_name}` declares WMode {content_wmode} in its stream but /WMode {dict_wmode} in its dictionary"
                    ),
                );
            }
        }
        if let Some(use_cmap) = dict.get(b"UseCMap")
            && let Some(Object::Name(value)) = resolve(self.document, use_cmap)
            && !allowed_predefined(self.part, &value)
        {
            self.push(
                clause_cmap(self.part),
                format!(
                    "embedded CMap for composite font `/{font_name}` references /UseCMap /{}, which {} does not permit",
                    String::from_utf8_lossy(&value),
                    label(self.part)
                ),
            );
        }
        let Some(cmap_info) = dict
            .get(b"CIDSystemInfo")
            .and_then(|value| resolve_dict(self.document, value))
        else {
            return;
        };
        let Some(cmap_registry) = cmap_info
            .get(b"Registry")
            .and_then(|value| resolve_bytes(self.document, value))
        else {
            return;
        };
        let Some(cmap_ordering) = cmap_info
            .get(b"Ordering")
            .and_then(|value| resolve_bytes(self.document, value))
        else {
            return;
        };
        for descendant in descendants {
            let Some(info) = descendant
                .get(b"CIDSystemInfo")
                .and_then(|value| resolve_dict(self.document, value))
            else {
                continue;
            };
            let Some(registry) = info
                .get(b"Registry")
                .and_then(|value| resolve_bytes(self.document, value))
            else {
                continue;
            };
            let Some(ordering) = info
                .get(b"Ordering")
                .and_then(|value| resolve_bytes(self.document, value))
            else {
                continue;
            };
            if registry != cmap_registry || ordering != cmap_ordering {
                self.push(
                    clause_general(self.part),
                    format!(
                        "composite font `/{font_name}` descendant /CIDSystemInfo ({}/{}) does not match its embedded CMap /CIDSystemInfo ({}/{})",
                        String::from_utf8_lossy(&registry),
                        String::from_utf8_lossy(&ordering),
                        String::from_utf8_lossy(&cmap_registry),
                        String::from_utf8_lossy(&cmap_ordering)
                    ),
                );
            }
        }
    }

    fn cid_to_gid_map(&mut self, font_name: &str, descendants: &[Dictionary]) {
        for descendant in descendants {
            let subtype = descendant
                .get(b"Subtype")
                .and_then(|value| resolve_name(self.document, value));
            if subtype.as_deref() != Some(b"CIDFontType2")
                || !descriptor_has_program(self.document, descendant)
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
                self.push(
                    clause_cid(self.part),
                    format!(
                        "composite font `/{font_name}` embedded CIDFontType2 has no /CIDToGIDMap stream or /Identity, which {} requires",
                        label(self.part)
                    ),
                );
            }
        }
    }
}

/// Run the composite font clauses for the PDF/A part named by `part`.
pub(crate) fn composite_font_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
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
