//! PDF/A ExtGState black-generation keys.
//!
//! ISO 19005-1 §6.2.8 and ISO 19005-2/3/4 §6.2.5 forbid the `/BG`, `/BG2`,
//! `/UCR` and `/UCR2` entries (custom black generation and undercolour
//! removal) in an ExtGState dictionary. The walk covers page and Form XObject
//! resources with a visited set, a depth cap and a resource budget.

use pdf2::{Dictionary, Document, Object, ObjectId};
use std::collections::BTreeSet;

use crate::validate::Finding;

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

fn label(part: &[u8]) -> &'static str {
    match part {
        b"1" => "PDF/A-1",
        b"2" => "PDF/A-2",
        b"3" => "PDF/A-3",
        _ => "PDF/A-4",
    }
}

fn clause(part: &[u8]) -> &'static str {
    if part == b"1" { "6.2.8" } else { "6.2.5" }
}

/// Run the ExtGState black-generation clause for the PDF/A part `part`.
pub(crate) fn extgstate_keys_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut walker = Walker {
        document,
        part,
        findings: Vec::new(),
        seen_extgstate: BTreeSet::new(),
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
    findings: Vec<Finding>,
    seen_extgstate: BTreeSet<ObjectId>,
    seen_xobjects: BTreeSet<ObjectId>,
    budget: usize,
}

impl Walker<'_> {
    fn resources(&mut self, resources: &Dictionary, depth: usize) {
        if depth > MAX_RESOURCE_DEPTH || self.budget == 0 {
            return;
        }
        self.budget -= 1;
        if let Some(extgstate) = resources.get(b"ExtGState")
            && let Some(extgstate) = resolve_dict(self.document, extgstate)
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
                let name = String::from_utf8_lossy(name);
                for key in [&b"BG"[..], b"BG2", b"UCR", b"UCR2"] {
                    if dict.contains_key(key) {
                        let key = String::from_utf8_lossy(key);
                        self.findings.push(Finding {
                            check: "pdfa-black-generation",
                            clause: clause(self.part),
                            detail: format!(
                                "ExtGState `/{name}` carries a /{key} black-generation key, which {} forbids",
                                label(self.part)
                            ),
                        });
                    }
                }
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
                if subtype.as_deref() != Some(b"Form") {
                    continue;
                }
                if let Some(child) = stream.dict().get(b"Resources")
                    && let Some(child) = resolve_dict(self.document, child)
                {
                    self.resources(&child, depth + 1);
                }
            }
        }
    }
}
