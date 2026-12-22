//! PDF/A optional-content configuration `Order` completeness
//! (ISO 19005-2/3 §6.9; ISO 19005-4 §6.10).
//!
//! When an optional-content configuration carries `/Order`, the flattened
//! `Order` array shall reference every OCG listed in `/OCProperties /OCGs`.
//! The walk is bounded: the configuration and OCG arrays are capped, the order
//! tree stops at a depth and work budget, and indirect arrays are guarded by a
//! visited set so a cycle terminates.

use pdf2::{Dictionary, Document, Object, ObjectId};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_CONFIG_ENTRIES: usize = 4096;
const MAX_ORDER_DEPTH: usize = 32;
const MAX_ORDER_WORK: usize = 4096;

fn clause(part: &[u8]) -> &'static str {
    if part == b"4" { "6.10" } else { "6.9" }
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

struct OrderWalk<'a> {
    document: &'a Document,
    listed: BTreeSet<ObjectId>,
    seen_arrays: BTreeSet<ObjectId>,
    work: usize,
}

impl OrderWalk<'_> {
    fn collect(&mut self, object: &Object, depth: usize) {
        if depth > MAX_ORDER_DEPTH || self.work == 0 {
            return;
        }
        self.work -= 1;
        match object {
            Object::Array(items) => {
                for item in items {
                    if self.work == 0 {
                        return;
                    }
                    self.collect(item, depth + 1);
                }
            }
            Object::Reference(id) => {
                if !self.seen_arrays.insert(*id) {
                    return;
                }
                match self.document.get_object(*id) {
                    Ok(Object::Array(items)) => {
                        for item in &items {
                            if self.work == 0 {
                                return;
                            }
                            self.collect(item, depth + 1);
                        }
                    }
                    _ => {
                        self.listed.insert(*id);
                    }
                }
            }
            _ => {}
        }
    }
}

/// Run the optional-content `Order` clause for the PDF/A part named by `part`.
pub(crate) fn oc_order_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part == b"1" {
        return Vec::new();
    }
    let Ok(catalog) = document.catalog_dict() else {
        return Vec::new();
    };
    let Some(properties) = catalog
        .get(b"OCProperties")
        .and_then(|value| resolve_dict(document, value))
    else {
        return Vec::new();
    };
    let Some(Object::Array(ocgs)) = properties
        .get(b"OCGs")
        .and_then(|value| resolve(document, value))
    else {
        return Vec::new();
    };
    let mut all_ocgs = BTreeSet::new();
    for entry in ocgs.iter().take(MAX_CONFIG_ENTRIES) {
        if let Object::Reference(id) = entry {
            all_ocgs.insert(*id);
        }
    }
    if all_ocgs.is_empty() {
        return Vec::new();
    }
    let mut configs = Vec::new();
    if let Some(default) = properties
        .get(b"D")
        .and_then(|value| resolve_dict(document, value))
    {
        configs.push(("D", default));
    }
    if let Some(Object::Array(entries)) = properties
        .get(b"Configs")
        .and_then(|value| resolve(document, value))
    {
        for entry in entries.iter().take(MAX_CONFIG_ENTRIES) {
            if let Some(dict) = resolve_dict(document, entry) {
                configs.push(("Config", dict));
            }
        }
    }
    let mut findings = Vec::new();
    for (index, (kind, config)) in configs.into_iter().enumerate() {
        let Some(order) = config.get(b"Order") else {
            continue;
        };
        let mut walk = OrderWalk {
            document,
            listed: BTreeSet::new(),
            seen_arrays: BTreeSet::new(),
            work: MAX_ORDER_WORK,
        };
        walk.collect(order, 0);
        let missing: Vec<String> = all_ocgs
            .difference(&walk.listed)
            .take(8)
            .map(|id| id.number.to_string())
            .collect();
        if !missing.is_empty() {
            findings.push(Finding {
                check: "pdfa-oc-order",
                clause: clause(part),
                detail: format!(
                    "optional content configuration {index} ({kind}) /Order omits {} of {} OCG reference(s): {}",
                    all_ocgs.len().saturating_sub(walk.listed.intersection(&all_ocgs).count()),
                    all_ocgs.len(),
                    missing.join(", ")
                ),
            });
        }
    }
    findings
}
