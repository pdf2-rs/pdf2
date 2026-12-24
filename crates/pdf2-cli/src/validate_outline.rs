//! PDF 2.0 document outline clause (ISO 32000-2 §12.3.3, Table 151).
//!
//! The catalog `/Outlines` dictionary roots a hierarchy of outline items. Each
//! item shall be a dictionary with a text-string `/Title`, a `/Parent` that
//! resolves to a dictionary, and an integer `/Count` when present. The sibling
//! chains and child descents are bounded in depth, total items and visited
//! objects so a cyclic `/Next` or `/First` cannot hang the validator.

use pdf2::{Document, Object, ObjectId};
use std::collections::BTreeSet;

use super::{resolve, resolve_dict};
use crate::validate::Finding;

const CHECK: &str = "pdf2-outline";
const CLAUSE: &str = "12.3.3";
const MAX_ITEMS: usize = 65_536;
const MAX_DEPTH: usize = 32;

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

    /// Walk one sibling chain starting at `first`; each item may carry a
    /// `/First` child chain.
    fn items(&mut self, first: &Object, where_: &str, depth: usize) {
        if depth > MAX_DEPTH || self.work == 0 {
            return;
        }
        let mut current = first.clone();
        let mut index = 0usize;
        loop {
            if self.work == 0 || index >= MAX_ITEMS {
                break;
            }
            if let Object::Reference(id) = &current
                && !self.seen.insert(*id)
            {
                break;
            }
            let Some(dict) = resolve_dict(self.document, &current) else {
                self.push(format!("{where_} item {index} is not a dictionary"));
                break;
            };
            self.work -= 1;
            let label = format!("{where_} item {index}");
            match dict
                .get(b"Title")
                .map(|title| resolve(self.document, title))
            {
                None => self.push(format!("{label} has no /Title")),
                Some(Some(Object::String(_))) => {}
                Some(_) => self.push(format!("{label} has a /Title that is not a text string")),
            }
            match dict
                .get(b"Parent")
                .map(|parent| resolve(self.document, parent))
            {
                None => self.push(format!("{label} has no /Parent")),
                Some(Some(Object::Dictionary(_))) => {}
                Some(_) => self.push(format!(
                    "{label} has a /Parent that does not resolve to a dictionary"
                )),
            }
            if let Some(count) = dict.get(b"Count")
                && resolve(self.document, count)
                    .and_then(|object| object.as_integer())
                    .is_none()
            {
                self.push(format!("{label} has a /Count that is not an integer"));
            }
            if let Some(child) = dict.get(b"First") {
                self.items(child, &format!("{label} /First"), depth + 1);
            }
            index += 1;
            let Some(next) = dict.get(b"Next") else {
                break;
            };
            current = next.clone();
        }
    }
}

/// Run the document outline clause.
pub(crate) fn outline_rules(document: &Document) -> Vec<Finding> {
    let Ok(catalog) = document.catalog_dict() else {
        return Vec::new();
    };
    let Some(outlines) = catalog.get(b"Outlines") else {
        return Vec::new();
    };
    let mut walk = Walk {
        document,
        seen: BTreeSet::new(),
        work: MAX_ITEMS,
        findings: Vec::new(),
    };
    let Some(root) = resolve_dict(document, outlines) else {
        walk.push("catalog /Outlines is not a dictionary".to_owned());
        return walk.findings;
    };
    if let Some(first) = root.get(b"First") {
        walk.items(first, "catalog /Outlines", 0);
    }
    walk.findings
}
