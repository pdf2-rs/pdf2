//! PDF 2.0 explicit destination clause (ISO 32000-2 §12.3.2.2, Table 149).
//!
//! An explicit destination array's first element shall be an indirect page
//! reference or a non-negative page number, followed by a fit type name whose
//! argument count and argument types match the syntax the standard gives it.
//! The catalog `/Dests` dictionary and the `/Names /Dests` name tree are
//! walked, bounded in depth, entries and visited objects.

use pdf2::{Document, Object, ObjectId};
use std::collections::BTreeSet;

use super::{resolve, resolve_dict, resolve_name};
use crate::validate::Finding;

const CHECK: &str = "pdf2-destination";
const CLAUSE: &str = "12.3.2.2";
const MAX_TREE_DEPTH: usize = 32;
const MAX_ENTRIES: usize = 65_536;

struct Walk<'a> {
    document: &'a Document,
    seen: BTreeSet<ObjectId>,
    work: usize,
    findings: Vec<Finding>,
}

impl Walk<'_> {
    fn push(&mut self, detail: String) {
        self.findings.push(Finding {
            check: CHECK,
            clause: CLAUSE,
            detail,
        });
    }

    fn destination(&mut self, object: &Object, where_: &str, depth: usize) {
        if depth > MAX_TREE_DEPTH || self.work == 0 {
            return;
        }
        if let Object::Reference(id) = object
            && !self.seen.insert(*id)
        {
            return;
        }
        let Some(resolved) = resolve(self.document, object) else {
            self.push(format!("{where_} does not resolve"));
            return;
        };
        match resolved {
            Object::Array(items) => {
                self.work -= 1;
                self.destination_array(&items, where_);
            }
            Object::Dictionary(dict) => {
                if let Some(dest) = dict.get(b"D") {
                    self.work -= 1;
                    self.destination(dest, &format!("{where_} /D"), depth + 1);
                }
            }
            _ => {}
        }
    }

    fn destination_array(&mut self, items: &[Object], where_: &str) {
        let Some(first) = items.first() else {
            self.push(format!("{where_}: explicit destination is an empty array"));
            return;
        };
        let first_ok = match (first, resolve(self.document, first)) {
            (Object::Reference(_), Some(Object::Dictionary(_))) => true,
            (_, Some(Object::Integer(number))) => number >= 0,
            _ => false,
        };
        if !first_ok {
            self.push(format!(
                "{where_}: explicit destination first element is not a page reference or a non-negative page number"
            ));
        }
        let Some(fit) = items.get(1) else {
            self.push(format!("{where_}: explicit destination has no fit type"));
            return;
        };
        let Some(name) = resolve_name(self.document, fit) else {
            self.push(format!("{where_}: destination fit type is not a name"));
            return;
        };
        let expected = match name.as_slice() {
            b"XYZ" => Some(3usize),
            b"Fit" | b"FitB" => Some(0),
            b"FitH" | b"FitV" | b"FitBH" | b"FitBV" => Some(1),
            b"FitR" => Some(4),
            _ => None,
        };
        let Some(expected) = expected else {
            self.push(format!(
                "{where_}: unknown destination fit type /{}",
                String::from_utf8_lossy(&name)
            ));
            return;
        };
        let arguments = &items[2..];
        if arguments.len() != expected {
            self.push(format!(
                "{where_}: /{} takes {expected} argument(s) but the destination gives {}",
                String::from_utf8_lossy(&name),
                arguments.len()
            ));
            return;
        }
        for (index, argument) in arguments.iter().enumerate() {
            if !matches!(
                resolve(self.document, argument),
                Some(Object::Integer(_) | Object::Real(_) | Object::Null)
            ) {
                self.push(format!(
                    "{where_}: /{} argument {index} is not a number or null",
                    String::from_utf8_lossy(&name)
                ));
            }
        }
    }

    fn name_tree(&mut self, object: &Object, depth: usize, where_: &str) {
        if depth > MAX_TREE_DEPTH || self.work == 0 {
            return;
        }
        let target = match object {
            Object::Reference(id) => {
                if !self.seen.insert(*id) {
                    return;
                }
                match self.document.get_object(*id) {
                    Ok(object) => object,
                    Err(_) => {
                        self.push(format!("{where_} does not resolve"));
                        return;
                    }
                }
            }
            other => other.clone(),
        };
        let Object::Dictionary(dict) = target else {
            self.push(format!("{where_} is not a dictionary"));
            return;
        };
        self.work -= 1;
        if let Some(names) = dict.get(b"Names") {
            let Some(Object::Array(items)) = resolve(self.document, names) else {
                self.push(format!("{where_} /Names is not an array"));
                return;
            };
            for (index, pair) in items.chunks(2).enumerate() {
                if self.work == 0 {
                    break;
                }
                let Some(value) = pair.get(1) else {
                    break;
                };
                self.work -= 1;
                self.destination(value, &format!("{where_} /Names entry {index}"), 0);
            }
        }
        if let Some(kids) = dict.get(b"Kids") {
            match resolve(self.document, kids) {
                Some(Object::Array(items)) => {
                    for (index, kid) in items.iter().enumerate() {
                        if self.work == 0 {
                            break;
                        }
                        let label = format!("{where_} /Kids entry {index}");
                        self.name_tree(kid, depth + 1, &label);
                    }
                }
                Some(_) => self.push(format!("{where_} /Kids is not an array")),
                None => self.push(format!("{where_} /Kids does not resolve")),
            }
        }
    }
}

/// Run the explicit destination clause.
pub(crate) fn destination_rules(document: &Document) -> Vec<Finding> {
    let Ok(catalog) = document.catalog_dict() else {
        return Vec::new();
    };
    let mut walk = Walk {
        document,
        seen: BTreeSet::new(),
        work: MAX_ENTRIES,
        findings: Vec::new(),
    };
    if let Some(dests) = catalog.get(b"Dests") {
        match resolve_dict(document, dests) {
            Some(dict) => {
                for (key, value) in dict.iter().take(MAX_ENTRIES) {
                    if walk.work == 0 {
                        break;
                    }
                    let where_ = format!("catalog /Dests entry `{}`", String::from_utf8_lossy(key));
                    walk.destination(value, &where_, 0);
                }
            }
            None => walk.push("catalog /Dests is not a dictionary".to_owned()),
        }
    }
    if let Some(names) = catalog.get(b"Names")
        && let Some(names) = resolve_dict(document, names)
        && let Some(dests) = names.get(b"Dests")
    {
        walk.name_tree(dests, 0, "catalog /Names /Dests");
    }
    walk.findings
}
