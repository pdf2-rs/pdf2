//! PDF 2.0 action dictionary clause (ISO 32000-2 §12.6.2, Table 196).
//!
//! An action dictionary shall carry a `/S` name naming its action type, and
//! its optional `/Next` entry shall be an action dictionary or an array of
//! action dictionaries. Actions reachable from the catalog `/OpenAction` and
//! `/AA`, page `/AA`, and annotation `/A`/`/AA` are walked, bounded in depth,
//! total work, annotations and visited objects.

use pdf2::{Dictionary, Document, Object, ObjectId};
use std::collections::BTreeSet;

use super::{resolve, resolve_dict, resolve_name};
use crate::validate::Finding;

const CHECK: &str = "pdf2-action-dictionary";
const CLAUSE: &str = "12.6.2";
const MAX_DEPTH: usize = 32;
const MAX_WORK: usize = 65_536;
const MAX_ANNOTATIONS: usize = 4096;

struct Walk<'a> {
    document: &'a Document,
    seen_actions: BTreeSet<ObjectId>,
    seen_annotations: BTreeSet<ObjectId>,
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

    fn action_object(&mut self, object: &Object, where_: &str, depth: usize) {
        if depth > MAX_DEPTH || self.work == 0 {
            return;
        }
        if let Object::Reference(id) = object
            && !self.seen_actions.insert(*id)
        {
            return;
        }
        let Some(resolved) = resolve(self.document, object) else {
            self.push(format!("{where_} does not resolve"));
            return;
        };
        match resolved {
            Object::Dictionary(dict) => self.action_dict(&dict, where_, depth),
            Object::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    if self.work == 0 {
                        break;
                    }
                    let label = format!("{where_} entry {index}");
                    if matches!(resolve(self.document, item), Some(Object::Dictionary(_))) {
                        self.action_object(item, &label, depth + 1);
                    } else {
                        self.push(format!("{label} is not an action dictionary"));
                    }
                }
            }
            _ => self.push(format!("{where_} is not an action dictionary")),
        }
    }

    fn action_dict(&mut self, dict: &Dictionary, where_: &str, depth: usize) {
        if depth > MAX_DEPTH || self.work == 0 {
            return;
        }
        self.work -= 1;
        match dict.get(b"S") {
            Some(s) => {
                if resolve_name(self.document, s).is_none() {
                    self.push(format!("{where_}: /S is not a name"));
                }
            }
            None => self.push(format!("{where_}: action dictionary has no /S")),
        }
        if let Some(next) = dict.get(b"Next") {
            self.action_object(next, &format!("{where_} /Next"), depth + 1);
        }
    }

    fn open_action(&mut self, object: &Object) {
        if let Object::Reference(id) = object
            && !self.seen_actions.insert(*id)
        {
            return;
        }
        if let Some(Object::Dictionary(dict)) = resolve(self.document, object) {
            self.action_dict(&dict, "catalog /OpenAction", 0);
        }
    }

    fn additional_actions(&mut self, object: &Object, where_: &str) {
        let Some(aa) = resolve_dict(self.document, object) else {
            return;
        };
        for (key, action) in aa.iter() {
            if self.work == 0 {
                break;
            }
            let label = format!("{where_} /{}", String::from_utf8_lossy(key));
            self.action_object(action, &label, 0);
        }
    }
}

/// Run the action dictionary clause.
pub(crate) fn action_dictionary_rules(document: &Document) -> Vec<Finding> {
    let Ok(catalog) = document.catalog_dict() else {
        return Vec::new();
    };
    let mut walk = Walk {
        document,
        seen_actions: BTreeSet::new(),
        seen_annotations: BTreeSet::new(),
        work: MAX_WORK,
        findings: Vec::new(),
    };
    if let Some(open) = catalog.get(b"OpenAction") {
        walk.open_action(open);
    }
    if let Some(aa) = catalog.get(b"AA") {
        walk.additional_actions(aa, "catalog /AA");
    }
    let Ok(pages) = document.pages() else {
        return walk.findings;
    };
    for (page_index, page) in pages.iter().enumerate() {
        let Some(id) = page.id else {
            continue;
        };
        let Ok(Object::Dictionary(dict)) = document.get_object(id) else {
            continue;
        };
        if let Some(aa) = dict.get(b"AA") {
            walk.additional_actions(aa, &format!("page {page_index} /AA"));
        }
        let Some(annots) = dict.get(b"Annots") else {
            continue;
        };
        let Some(Object::Array(items)) = resolve(document, annots) else {
            continue;
        };
        for (annot_index, item) in items.iter().take(MAX_ANNOTATIONS).enumerate() {
            if let Object::Reference(id) = item
                && !walk.seen_annotations.insert(*id)
            {
                continue;
            }
            let Some(annot) = resolve_dict(document, item) else {
                continue;
            };
            let where_ = format!("page {page_index} annotation {annot_index}");
            if let Some(action) = annot.get(b"A") {
                walk.action_object(action, &format!("{where_} /A"), 0);
            }
            if let Some(aa) = annot.get(b"AA") {
                walk.additional_actions(aa, &format!("{where_} /AA"));
            }
        }
    }
    walk.findings
}
