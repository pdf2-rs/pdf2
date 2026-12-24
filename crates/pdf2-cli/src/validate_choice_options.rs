//! PDF 2.0 choice-field option clause (ISO 32000-2 §12.7.4.4).
//!
//! A choice field's `/Opt` array entries shall be text strings or two-element
//! arrays of text strings (export value and display text), and `/I` shall
//! carry integer indices into `/Opt` within range. The field walk starts at
//! `/AcroForm /Fields` and follows `/Kids`, bounded in depth and visits.

use pdf2::{Dictionary, Document, Object};
use std::collections::BTreeSet;

use crate::validate::Finding;

const CHECK: &str = "pdf2-choice-options";
const CLAUSE: &str = "12.7.4.4";
const MAX_FIELD_DEPTH: usize = 32;
const MAX_FIELDS: usize = 65_536;
const MAX_PARENT_DEPTH: usize = 16;

fn resolve(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

fn resolve_name(document: &Document, object: &Object) -> Option<Vec<u8>> {
    match resolve(document, object)? {
        Object::Name(name) => Some(name),
        _ => None,
    }
}

fn resolve_string(document: &Document, object: &Object) -> Option<Vec<u8>> {
    match resolve(document, object)? {
        Object::String(text) => Some(text.as_bytes().to_vec()),
        _ => None,
    }
}

fn effective_field_type(document: &Document, field: &Dictionary) -> Option<Vec<u8>> {
    if let Some(ft) = field
        .get(b"FT")
        .and_then(|value| resolve_name(document, value))
    {
        return Some(ft);
    }
    let mut visited = BTreeSet::new();
    let mut next = field.get(b"Parent").cloned();
    for _ in 0..MAX_PARENT_DEPTH {
        let object = next?;
        if let Object::Reference(id) = object
            && !visited.insert(id)
        {
            return None;
        }
        let parent = resolve(document, &object).and_then(|object| object.as_dict().cloned())?;
        if let Some(ft) = parent
            .get(b"FT")
            .and_then(|value| resolve_name(document, value))
        {
            return Some(ft);
        }
        next = parent.get(b"Parent").cloned();
    }
    None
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

    fn fields(&mut self, object: &Object, depth: usize) {
        if depth > MAX_FIELD_DEPTH || self.work == 0 {
            return;
        }
        self.work -= 1;
        let Some(Object::Array(items)) = resolve(self.document, object) else {
            return;
        };
        for item in items.iter() {
            if self.work == 0 {
                break;
            }
            let Some(field) =
                resolve(self.document, item).and_then(|object| object.as_dict().cloned())
            else {
                continue;
            };
            self.field(&field);
            if let Some(kids) = field.get(b"Kids") {
                self.fields(kids, depth + 1);
            }
        }
    }

    fn field(&mut self, field: &Dictionary) {
        if !matches!(
            effective_field_type(self.document, field).as_deref(),
            Some(b"Ch")
        ) {
            return;
        }
        let name = field
            .get(b"T")
            .and_then(|value| resolve_string(self.document, value))
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        let where_ = name.as_deref().map_or_else(
            || "choice field".to_owned(),
            |name| format!("choice field `{name}`"),
        );
        let mut option_count = None;
        if let Some(opt) = field.get(b"Opt") {
            match resolve(self.document, opt) {
                Some(Object::Array(entries)) => {
                    option_count = Some(entries.len());
                    for (index, entry) in entries.iter().enumerate() {
                        let valid = match resolve(self.document, entry) {
                            Some(Object::String(_)) => true,
                            Some(Object::Array(pair)) if pair.len() == 2 => pair
                                .iter()
                                .all(|value| resolve_string(self.document, value).is_some()),
                            _ => false,
                        };
                        if !valid {
                            self.push(format!(
                                "{where_}: /Opt entry {index} is not a text string or a two-string export/display array"
                            ));
                        }
                    }
                }
                Some(_) => self.push(format!("{where_}: /Opt is not an array")),
                None => self.push(format!("{where_}: /Opt does not resolve")),
            }
        }
        if let Some(indices) = field.get(b"I") {
            let resolved = match resolve(self.document, indices) {
                Some(resolved) => resolved,
                None => {
                    self.push(format!("{where_}: /I does not resolve"));
                    return;
                }
            };
            let Object::Array(entries) = resolved else {
                self.push(format!("{where_}: /I is not an array"));
                return;
            };
            if option_count.is_none() {
                self.push(format!(
                    "{where_}: carries /I without an /Opt array for it to index"
                ));
                return;
            }
            for (index, entry) in entries.iter().enumerate() {
                let Some(value) = resolve(self.document, entry) else {
                    self.push(format!("{where_}: /I entry {index} does not resolve"));
                    continue;
                };
                let Some(value) = value.as_integer() else {
                    self.push(format!("{where_}: /I entry {index} is not an integer"));
                    continue;
                };
                if let Some(count) = option_count
                    && (value < 0 || value as usize >= count)
                {
                    self.push(format!(
                        "{where_}: /I entry {value} is outside the /Opt range of {count} entries"
                    ));
                }
            }
        }
    }
}

/// Run the choice-field option clause.
pub(crate) fn choice_option_rules(document: &Document) -> Vec<Finding> {
    let Ok(catalog) = document.catalog_dict() else {
        return Vec::new();
    };
    let Some(acroform) = catalog
        .get(b"AcroForm")
        .and_then(|value| resolve(document, value))
        .and_then(|object| object.as_dict().cloned())
    else {
        return Vec::new();
    };
    let Some(fields) = acroform.get(b"Fields") else {
        return Vec::new();
    };
    let mut walk = Walk {
        document,
        work: MAX_FIELDS,
        findings: Vec::new(),
    };
    walk.fields(fields, 0);
    walk.findings
}
