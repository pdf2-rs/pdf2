//! PDF 2.0 interactive-form sibling field name clause (ISO 32000-2 §12.7.3.2).
//!
//! Fields sharing a parent shall have distinct partial field names (`/T`), and
//! a partial field name shall be a text string. The walk starts at the catalog
//! `/AcroForm /Fields` array and follows `/Kids`, bounded in depth and visits.

use pdf2::{Document, Object};
use std::collections::BTreeMap;

use crate::validate::Finding;

const CHECK: &str = "pdf2-form-field-name";
const CLAUSE: &str = "12.7.3.2";
const MAX_FIELD_DEPTH: usize = 32;
const MAX_FIELDS: usize = 65_536;

fn resolve(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

struct Walk<'a> {
    document: &'a Document,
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

    fn siblings(&mut self, object: &Object, where_: &str, depth: usize) {
        if depth > MAX_FIELD_DEPTH || self.work == 0 {
            return;
        }
        self.work -= 1;
        let items = match resolve(self.document, object) {
            Some(Object::Array(items)) => items,
            Some(_) => {
                self.push(format!("{where_} is not an array"));
                return;
            }
            None => {
                self.push(format!("{where_} does not resolve"));
                return;
            }
        };
        let mut names: BTreeMap<Vec<u8>, usize> = BTreeMap::new();
        for (index, item) in items.iter().enumerate() {
            if self.work == 0 {
                break;
            }
            let Some(field) =
                resolve(self.document, item).and_then(|object| object.as_dict().cloned())
            else {
                self.push(format!("{where_} entry {index} is not a dictionary"));
                continue;
            };
            if let Some(t) = field.get(b"T") {
                match resolve(self.document, t) {
                    Some(Object::String(text)) => {
                        let name = text.as_bytes().to_vec();
                        if name.is_empty() {
                            self.push(format!(
                                "{where_} entry {index} has an empty partial field name /T"
                            ));
                        } else if let Some(first) = names.get(&name) {
                            self.push(format!(
                                "{where_}: entries {first} and {index} share the partial field name `{}`",
                                String::from_utf8_lossy(&name)
                            ));
                        } else {
                            names.insert(name, index);
                        }
                    }
                    _ => self.push(format!(
                        "{where_} entry {index} has a /T that is not a text string"
                    )),
                }
            }
            if let Some(kids) = field.get(b"Kids") {
                let kids_where = format!("{where_} entry {index} /Kids");
                self.siblings(kids, &kids_where, depth + 1);
            }
        }
    }
}

/// Run the form sibling field-name clause.
pub(crate) fn form_field_name_rules(document: &Document) -> Vec<Finding> {
    let Ok(catalog) = document.catalog_dict() else {
        return Vec::new();
    };
    let Some(acroform) = catalog.get(b"AcroForm") else {
        return Vec::new();
    };
    let mut walk = Walk {
        document,
        work: MAX_FIELDS,
        findings: Vec::new(),
    };
    let resolved = match resolve(document, acroform) {
        Some(resolved) => resolved,
        None => {
            walk.push("the catalog /AcroForm does not resolve".to_owned());
            return walk.findings;
        }
    };
    let Some(acroform) = resolved.as_dict() else {
        walk.push("the catalog /AcroForm is not a dictionary".to_owned());
        return walk.findings;
    };
    if let Some(fields) = acroform.get(b"Fields") {
        walk.siblings(fields, "the AcroForm /Fields array", 0);
    }
    walk.findings
}
