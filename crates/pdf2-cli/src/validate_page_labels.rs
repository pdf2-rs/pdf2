//! PDF 2.0 page-label number tree clause (ISO 32000-2 §12.4.2).
//!
//! The catalog `/PageLabels` number tree shall have `/Nums` pairs whose keys
//! are non-negative integers in strictly increasing order, and each label
//! dictionary's `/S` style, `/St` start number and `/P` prefix shall have the
//! types and ranges the standard defines. The tree walk is bounded in depth,
//! total rules and visited nodes.

use pdf2::{Document, Object, ObjectId};
use std::collections::BTreeSet;

use crate::validate::Finding;

const CHECK: &str = "pdf2-page-labels";
const CLAUSE: &str = "12.4.2";
const MAX_TREE_DEPTH: usize = 32;
const MAX_RULES: usize = 65_536;

fn resolve(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

fn resolve_integer(document: &Document, object: &Object) -> Option<i64> {
    resolve(document, object)?.as_integer()
}

fn resolve_name(document: &Document, object: &Object) -> Option<Vec<u8>> {
    match resolve(document, object)? {
        Object::Name(name) => Some(name),
        _ => None,
    }
}

struct Walk<'a> {
    document: &'a Document,
    seen: BTreeSet<ObjectId>,
    work: usize,
    last_key: Option<i64>,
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

    fn node(&mut self, object: &Object, depth: usize, where_: &str) {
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
        if !dict.contains_key(b"Nums") && !dict.contains_key(b"Kids") {
            self.push(format!("{where_} has neither /Nums nor /Kids"));
            return;
        }
        if let Some(nums) = dict.get(b"Nums") {
            self.nums(nums, where_);
        }
        if let Some(kids) = dict.get(b"Kids") {
            match resolve(self.document, kids) {
                Some(Object::Array(items)) => {
                    for (index, kid) in items.iter().enumerate() {
                        if self.work == 0 {
                            break;
                        }
                        let label = format!("{where_} /Kids entry {index}");
                        self.node(kid, depth + 1, &label);
                    }
                }
                Some(_) => self.push(format!("{where_} /Kids is not an array")),
                None => self.push(format!("{where_} /Kids does not resolve")),
            }
        }
    }

    fn nums(&mut self, object: &Object, where_: &str) {
        let resolved = match resolve(self.document, object) {
            Some(resolved) => resolved,
            None => {
                self.push(format!("{where_} /Nums does not resolve"));
                return;
            }
        };
        let Object::Array(items) = resolved else {
            self.push(format!("{where_} /Nums is not an array"));
            return;
        };
        if items.len() % 2 != 0 {
            self.push(format!(
                "{where_} /Nums has {} entries; it must have key/value pairs",
                items.len()
            ));
        }
        for pair in items.chunks(2) {
            if self.work == 0 {
                break;
            }
            let Some(raw_key) = pair.first() else {
                break;
            };
            let Some(value) = pair.get(1) else {
                break;
            };
            self.work -= 1;
            let Some(key) = resolve_integer(self.document, raw_key) else {
                self.push(format!("{where_} /Nums has a key that is not an integer"));
                continue;
            };
            if key < 0 {
                self.push(format!(
                    "{where_} /Nums key {key} is negative; page indices are non-negative"
                ));
                continue;
            }
            if let Some(previous) = self.last_key
                && key <= previous
            {
                self.push(format!(
                    "{where_} /Nums key {key} does not follow the preceding key {previous}; keys must be strictly increasing"
                ));
            }
            self.last_key = Some(key);
            self.label(value, key, where_);
        }
    }

    fn label(&mut self, object: &Object, key: i64, where_: &str) {
        let Some(dict) =
            resolve(self.document, object).and_then(|object| object.as_dict().cloned())
        else {
            self.push(format!(
                "{where_} /Nums value for key {key} is not a label dictionary"
            ));
            return;
        };
        if let Some(style) = dict.get(b"S") {
            match resolve_name(self.document, style) {
                Some(name) if matches!(name.as_slice(), b"D" | b"R" | b"r" | b"A" | b"a") => {}
                Some(name) => self.push(format!(
                    "{where_} label for key {key} has /S /{}; the style must be D, R, r, A or a",
                    String::from_utf8_lossy(&name)
                )),
                None => self.push(format!(
                    "{where_} label for key {key} has a /S that is not a name"
                )),
            }
        }
        if let Some(start) = dict.get(b"St") {
            match resolve_integer(self.document, start) {
                Some(value) if value >= 1 => {}
                Some(value) => self.push(format!(
                    "{where_} label for key {key} has /St {value}; the starting number must be positive"
                )),
                None => self.push(format!(
                    "{where_} label for key {key} has a /St that is not an integer"
                )),
            }
        }
        if let Some(prefix) = dict.get(b"P")
            && !matches!(resolve(self.document, prefix), Some(Object::String(_)))
        {
            self.push(format!(
                "{where_} label for key {key} has a /P that is not a text string"
            ));
        }
    }
}

/// Run the page-label number tree clause.
pub(crate) fn page_label_rules(document: &Document) -> Vec<Finding> {
    let Ok(catalog) = document.catalog_dict() else {
        return Vec::new();
    };
    let Some(labels) = catalog.get(b"PageLabels") else {
        return Vec::new();
    };
    let mut walk = Walk {
        document,
        seen: BTreeSet::new(),
        work: MAX_RULES,
        last_key: None,
        findings: Vec::new(),
    };
    walk.node(labels, 0, "the catalog /PageLabels tree");
    walk.findings
}
