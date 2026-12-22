//! PDF/A halftone clauses (ISO 19005-2/3/4 §6.2.5).
//!
//! Graphics-state dictionaries are reached from page and Form XObject
//! `/Resources /ExtGState`; every `/HT` halftone dictionary is checked for the
//! permitted `/HalftoneType` values, the forbidden `/HalftoneName` key and a
//! `/TransferFunction` on a primary or default colorant. The walk is bounded by
//! a visited-object set, a resource budget and a depth cap.

use pdf2::{Dictionary, Document, Object, ObjectId};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_RESOURCE_DEPTH: usize = 16;
const MAX_RESOURCE_DICTIONARIES: usize = 1024;
const MAX_HALFTONE_DEPTH: usize = 8;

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

struct Checker<'a> {
    document: &'a Document,
    part: &'a [u8],
    findings: Vec<Finding>,
    seen_xobjects: BTreeSet<ObjectId>,
    seen_extgstate: BTreeSet<ObjectId>,
    seen_halftone: BTreeSet<ObjectId>,
    budget: usize,
}

impl Checker<'_> {
    fn push(&mut self, detail: String) {
        self.findings.push(Finding {
            check: "pdfa-halftone",
            clause: "6.2.5",
            detail,
        });
    }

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
                let name = String::from_utf8_lossy(name);
                self.extgstate(&dict, &name);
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

    fn extgstate(&mut self, dict: &Dictionary, name: &str) {
        let Some(ht) = dict.get(b"HT") else {
            return;
        };
        self.halftone(ht, &format!("ExtGState `/{name}` /HT"), None, 0);
    }

    fn halftone(&mut self, object: &Object, where_: &str, colorant: Option<&[u8]>, depth: usize) {
        if depth > MAX_HALFTONE_DEPTH {
            return;
        }
        if let Object::Reference(id) = object
            && !self.seen_halftone.insert(*id)
        {
            return;
        }
        let resolved = resolve(self.document, object);
        let dict = match resolved {
            Some(Object::Dictionary(dict)) => dict,
            Some(Object::Stream(stream)) => stream.dict().clone(),
            Some(Object::Name(name)) if name == b"Default" => return,
            _ => return,
        };
        let halftone_type = dict
            .get(b"HalftoneType")
            .and_then(|value| resolve(self.document, value))
            .and_then(|value| value.as_integer());
        if !matches!(halftone_type, Some(1 | 5)) {
            let found =
                halftone_type.map_or_else(|| "missing".to_owned(), |value| value.to_string());
            self.push(format!(
                "{where_} halftone dictionary has /HalftoneType {found}; {} requires 1 or 5",
                label(self.part)
            ));
        }
        if dict.contains_key(b"HalftoneName") {
            self.push(format!(
                "{where_} halftone dictionary carries /HalftoneName, which {} forbids",
                label(self.part)
            ));
        }
        let has_transfer = dict.contains_key(b"TransferFunction");
        let named_colorant = colorant.map(ToOwned::to_owned).or_else(|| {
            dict.get(b"ColorantName")
                .and_then(|value| resolve_name(self.document, value))
        });
        let primary = match named_colorant.as_deref() {
            None => true,
            Some(name) => matches!(
                name,
                b"Default" | b"Cyan" | b"Magenta" | b"Yellow" | b"Black"
            ),
        };
        if primary && has_transfer {
            let colorant = named_colorant.as_deref().map_or_else(
                || "the default colorant".to_owned(),
                |name| format!("colorant /{}", String::from_utf8_lossy(name)),
            );
            self.push(format!(
                "{where_} halftone dictionary carries /TransferFunction for {colorant}, which {} forbids",
                label(self.part)
            ));
        }
        if halftone_type == Some(5) {
            // A Type 5 dictionary maps colorant names to halftone dictionaries.
            for (key, value) in dict.iter() {
                if key == b"HalftoneType" || key == b"HalftoneName" {
                    continue;
                }
                let looks_nested = matches!(
                    resolve(self.document, value),
                    Some(Object::Dictionary(_) | Object::Stream(_))
                );
                if looks_nested {
                    let child = format!("{where_} /{}", String::from_utf8_lossy(key));
                    self.halftone(value, &child, Some(key), depth + 1);
                }
            }
        }
    }
}

/// Run the halftone clause for the PDF/A part named by `part`.
pub(crate) fn halftone_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part == b"1" {
        // PDF/A-1's §6.2.8 only restricts transfer functions; it has no
        // halftone-type clause.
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
        seen_halftone: BTreeSet::new(),
        budget: MAX_RESOURCE_DICTIONARIES,
    };
    for page in &pages {
        if let Some(resources) = &page.resources {
            checker.resources(resources, 0);
        }
    }
    checker.findings
}
