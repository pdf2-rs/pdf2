//! PDF/A embedded-font subset naming clauses (ISO 19005-1 §6.3.5; ISO
//! 19005-2/3 §6.2.11.4.2; ISO 19005-4 §6.2.10.4.2).
//!
//! A subset font name carries a tag of six uppercase ASCII letters followed by
//! `+` (for example `ABCDEF+FontName`), and the font descriptor's `/FontName`
//! agrees with the font dictionary's `/BaseFont`. Fonts are reached from page
//! and Form XObject resources with a visited set and a resource budget.

use pdf2::{Dictionary, Document, Object, ObjectId};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_RESOURCE_DEPTH: usize = 16;
const MAX_RESOURCE_DICTIONARIES: usize = 1024;
const MAX_DESCENDANTS: usize = 64;

fn clause(part: &[u8]) -> &'static str {
    match part {
        b"1" => "6.3.5",
        b"2" | b"3" => "6.2.11.4.2",
        _ => "6.2.10.4.2",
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

/// Whether a font name carries a well-formed subset tag: six uppercase ASCII
/// letters followed by `+` and a non-empty base name.
fn subset_tag_ok(name: &[u8]) -> bool {
    let Some(plus) = name.iter().position(|&byte| byte == b'+') else {
        return true;
    };
    plus == 6 && name[..plus].iter().all(u8::is_ascii_uppercase) && name.len() > plus + 1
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
            check: "pdfa-font-subset",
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

    fn font(&mut self, font: &Dictionary, resource: &[u8]) {
        let subtype = font
            .get(b"Subtype")
            .and_then(|value| resolve_name(self.document, value));
        let resource = String::from_utf8_lossy(resource);
        if subtype.as_deref() == Some(b"Type0") {
            let top = font
                .get(b"BaseFont")
                .and_then(|value| resolve_name(self.document, value));
            if let Some(top) = top.as_deref() {
                self.check_name(top, &format!("composite font `/{resource}`"));
            }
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
            for (index, descendant) in descendants.iter().enumerate() {
                let base = descendant
                    .get(b"BaseFont")
                    .and_then(|value| resolve_name(self.document, value))
                    .or_else(|| top.clone());
                if let Some(base) = base.as_deref() {
                    self.check_name(
                        base,
                        &format!("composite font `/{resource}` descendant {index}"),
                    );
                    if let Some(descriptor) = descendant
                        .get(b"FontDescriptor")
                        .and_then(|value| resolve_dict(self.document, value))
                    {
                        self.check_descriptor(
                            descriptor
                                .get(b"FontName")
                                .and_then(|value| resolve_name(self.document, value))
                                .as_deref(),
                            base,
                            &format!("composite font `/{resource}` descendant {index}"),
                        );
                    }
                }
            }
            return;
        }
        if matches!(subtype.as_deref(), None | Some(b"Type3")) {
            return;
        }
        let Some(base) = font
            .get(b"BaseFont")
            .and_then(|value| resolve_name(self.document, value))
        else {
            return;
        };
        let where_ = format!("font `/{resource}`");
        self.check_name(&base, &where_);
        if let Some(descriptor) = font
            .get(b"FontDescriptor")
            .and_then(|value| resolve_dict(self.document, value))
        {
            self.check_descriptor(
                descriptor
                    .get(b"FontName")
                    .and_then(|value| resolve_name(self.document, value))
                    .as_deref(),
                &base,
                &where_,
            );
        }
    }

    fn check_name(&mut self, name: &[u8], where_: &str) {
        if !subset_tag_ok(name) {
            self.push(format!(
                "{where_} has /BaseFont /{}, whose subset tag is not six uppercase ASCII letters followed by '+' and a base name; {} requires that subset tag form",
                String::from_utf8_lossy(name),
                label(self.part)
            ));
        }
    }

    fn check_descriptor(&mut self, font_name: Option<&[u8]>, base: &[u8], where_: &str) {
        if let Some(font_name) = font_name {
            if !subset_tag_ok(font_name) {
                self.push(format!(
                    "{where_} has /FontName /{}, whose subset tag is not six uppercase ASCII letters followed by '+' and a base name; {} requires that subset tag form",
                    String::from_utf8_lossy(font_name),
                    label(self.part)
                ));
            }
            if font_name != base {
                self.push(format!(
                    "{where_} has /FontName /{} while /BaseFont is /{}, so its descriptor name disagrees with its base font name",
                    String::from_utf8_lossy(font_name),
                    String::from_utf8_lossy(base)
                ));
            }
        }
    }
}

/// Run the font-subset naming clause for the PDF/A part named by `part`.
pub(crate) fn font_subset_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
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
