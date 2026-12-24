//! PDF 2.0 name tree clause (ISO 32000-2 §7.9.6, Table 36).
//!
//! Every name tree under the catalog `/Names` name dictionary shall have leaf
//! nodes whose `/Names` array is an even list of text-string keys and values,
//! with keys strictly ascending in byte order across the whole tree; internal
//! nodes carry `/Kids`, and every non-root node carries a two-string
//! `/Limits` array. The walk is bounded in depth, total entries and visited
//! objects.

use pdf2::{Document, Object, ObjectId};
use std::collections::BTreeSet;

use super::{resolve, resolve_dict};
use crate::validate::Finding;

const CHECK: &str = "pdf2-name-tree";
const CLAUSE: &str = "7.9.6";
const MAX_DEPTH: usize = 32;
const MAX_ENTRIES: usize = 65_536;

struct Walk<'a> {
    document: &'a Document,
    seen: BTreeSet<ObjectId>,
    work: usize,
    last_key: Option<Vec<u8>>,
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

    fn limits(&mut self, object: &Object, where_: &str) {
        let Some(resolved) = resolve(self.document, object) else {
            self.push(format!("{where_} /Limits does not resolve"));
            return;
        };
        let Object::Array(items) = resolved else {
            self.push(format!("{where_} /Limits is not an array"));
            return;
        };
        if items.len() != 2 {
            self.push(format!(
                "{where_} /Limits has {} entries; it must hold two text strings",
                items.len()
            ));
            return;
        }
        for (index, item) in items.iter().enumerate() {
            if !matches!(resolve(self.document, item), Some(Object::String(_))) {
                self.push(format!(
                    "{where_} /Limits entry {index} is not a text string"
                ));
            }
        }
    }

    fn names(&mut self, object: &Object, where_: &str) {
        let Some(resolved) = resolve(self.document, object) else {
            self.push(format!("{where_} /Names does not resolve"));
            return;
        };
        let Object::Array(items) = resolved else {
            self.push(format!("{where_} /Names is not an array"));
            return;
        };
        if items.len() % 2 != 0 {
            self.push(format!(
                "{where_} /Names has {} entries; it must hold key/value pairs",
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
            self.work -= 1;
            let key = match resolve(self.document, raw_key) {
                Some(Object::String(text)) => text.as_bytes().to_vec(),
                _ => {
                    self.push(format!(
                        "{where_} /Names has a key that is not a text string"
                    ));
                    continue;
                }
            };
            if let Some(previous) = &self.last_key
                && key.as_slice() <= previous.as_slice()
            {
                self.push(format!(
                    "{where_} /Names key `{}` does not follow the preceding key `{}`; keys must be strictly ascending",
                    String::from_utf8_lossy(&key),
                    String::from_utf8_lossy(previous)
                ));
            }
            self.last_key = Some(key);
        }
    }

    fn node(&mut self, object: &Object, depth: usize, is_root: bool, where_: &str) {
        if depth > MAX_DEPTH || self.work == 0 {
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
        let has_names = dict.contains_key(b"Names");
        let has_kids = dict.contains_key(b"Kids");
        if !has_names && !has_kids {
            self.push(format!("{where_} has neither /Names nor /Kids"));
            return;
        }
        match dict.get(b"Limits") {
            Some(limits) => self.limits(limits, where_),
            None if !is_root => self.push(format!("{where_} has no /Limits")),
            None => {}
        }
        if let Some(names) = dict.get(b"Names") {
            self.names(names, where_);
        }
        if let Some(kids) = dict.get(b"Kids") {
            match resolve(self.document, kids) {
                Some(Object::Array(items)) => {
                    for (index, kid) in items.iter().enumerate() {
                        if self.work == 0 {
                            break;
                        }
                        let label = format!("{where_} /Kids entry {index}");
                        self.node(kid, depth + 1, false, &label);
                    }
                }
                Some(_) => self.push(format!("{where_} /Kids is not an array")),
                None => self.push(format!("{where_} /Kids does not resolve")),
            }
        }
    }
}

/// Run the name tree clause.
pub(crate) fn name_tree_rules(document: &Document) -> Vec<Finding> {
    let Ok(catalog) = document.catalog_dict() else {
        return Vec::new();
    };
    let Some(names) = catalog.get(b"Names") else {
        return Vec::new();
    };
    let Some(dict) = resolve_dict(document, names) else {
        return vec![Finding {
            check: CHECK,
            clause: CLAUSE,
            detail: "catalog /Names is not a name dictionary".to_owned(),
        }];
    };
    let mut walk = Walk {
        document,
        seen: BTreeSet::new(),
        work: MAX_ENTRIES,
        last_key: None,
        findings: Vec::new(),
    };
    for (key, tree) in dict.iter() {
        if walk.work == 0 {
            break;
        }
        walk.last_key = None;
        let where_ = format!("catalog /Names /{}", String::from_utf8_lossy(key));
        walk.node(tree, 0, true, &where_);
    }
    walk.findings
}
