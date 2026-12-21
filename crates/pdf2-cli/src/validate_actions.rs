//! PDF/A action and annotation clauses: forbidden action types, named
//! actions, additional-actions dictionaries, annotation types and annotation
//! `/F` flags.
//!
//! Every walk is bounded: action `/Next` chains stop at 32 levels and a shared
//! budget, name trees and field trees at 32 levels with a visited-object set,
//! and annotations inherit the library's page and annotation caps.

use pdf2::{Dictionary, Document, Object, ObjectId};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_ACTION_DEPTH: usize = 32;
const MAX_WORK: usize = 4096;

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

fn is_pdfa1(part: &[u8]) -> bool {
    part == b"1"
}

fn is_pdfa4(part: &[u8]) -> bool {
    part == b"4"
}

fn label(part: &[u8]) -> &'static str {
    match part {
        b"1" => "PDF/A-1",
        b"2" => "PDF/A-2",
        b"3" => "PDF/A-3",
        _ => "PDF/A-4",
    }
}

fn action_clause(part: &[u8]) -> &'static str {
    if is_pdfa1(part) || is_pdfa4(part) {
        "6.6.1"
    } else {
        "6.5.1"
    }
}

fn forbidden_action(part: &[u8], action: &[u8]) -> bool {
    let common: &[&[u8]] = &[
        b"Launch",
        b"Sound",
        b"Movie",
        b"ResetForm",
        b"ImportData",
        b"Hide",
        b"Rendition",
        b"Trans",
        b"SetOCGState",
        b"GoTo3DView",
        b"SetState",
        b"NOP",
    ];
    if common.contains(&action) {
        return true;
    }
    if is_pdfa4(part) {
        false
    } else {
        action == b"JavaScript"
    }
}

fn named_action_ok(name: &[u8]) -> bool {
    matches!(name, b"NextPage" | b"PrevPage" | b"FirstPage" | b"LastPage")
}

fn annotation_type_allowed(part: &[u8], subtype: &[u8]) -> bool {
    const BASE: &[&[u8]] = &[
        b"Text",
        b"Link",
        b"FreeText",
        b"Line",
        b"Square",
        b"Circle",
        b"Polygon",
        b"PolyLine",
        b"Highlight",
        b"Underline",
        b"Squiggly",
        b"StrikeOut",
        b"Stamp",
        b"Caret",
        b"Ink",
        b"Popup",
        b"Widget",
        b"PrinterMark",
        b"TrapNet",
        b"Watermark",
    ];
    if BASE.contains(&subtype) {
        return true;
    }
    match part {
        b"1" => subtype == b"Screen",
        b"4" => matches!(subtype, b"Redact" | b"Projection"),
        _ => matches!(subtype, b"FileAttachment"),
    }
}

/// Run the action and annotation clauses for the PDF/A part named by `part`.
pub(crate) fn action_annotation_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let mut checker = Checker {
        document,
        part,
        findings: Vec::new(),
        seen_actions: BTreeSet::new(),
        work: MAX_WORK,
    };
    let catalog = document.catalog_dict().ok();
    if let Some(catalog) = &catalog {
        if let Some(open) = catalog.get(b"OpenAction") {
            checker.action_object(open, "catalog /OpenAction", 0);
        }
        if let Some(aa) = catalog.get(b"AA") {
            checker.additional_actions(aa, "catalog", true, false);
        }
        if let Some(names) = catalog.get(b"Names")
            && let Some(names) = resolve_dict(document, names)
            && let Some(tree) = names.get(b"JavaScript")
        {
            checker.name_tree(tree, "catalog /Names /JavaScript", 0);
        }
        if let Some(acroform) = catalog.get(b"AcroForm")
            && let Some(acroform) = resolve_dict(document, acroform)
            && let Some(fields) = acroform.get(b"Fields")
        {
            checker.fields(fields, 0);
        }
    }
    let Ok(pages) = document.pages() else {
        return checker.findings;
    };
    for (index, page) in pages.iter().enumerate() {
        let Some(id) = page.id else {
            continue;
        };
        let Ok(Object::Dictionary(dict)) = document.get_object(id) else {
            continue;
        };
        if let Some(aa) = dict.get(b"AA") {
            checker.additional_actions(aa, &format!("page {index}"), false, true);
        }
        let Some(annots) = dict.get(b"Annots") else {
            continue;
        };
        let Some(Object::Array(annots)) = resolve(document, annots) else {
            continue;
        };
        for (annot_index, entry) in annots.iter().enumerate() {
            let Some(annot) = resolve_dict(document, entry) else {
                continue;
            };
            let where_ = format!("page {index} annotation {annot_index}");
            checker.annotation(&annot, &where_);
        }
    }
    checker.findings
}

struct Checker<'a> {
    document: &'a Document,
    part: &'a [u8],
    findings: Vec<Finding>,
    seen_actions: BTreeSet<ObjectId>,
    work: usize,
}

impl Checker<'_> {
    fn push(&mut self, check: &'static str, clause: &'static str, detail: String) {
        self.findings.push(Finding {
            check,
            clause,
            detail,
        });
    }

    fn action_object(&mut self, object: &Object, where_: &str, depth: usize) {
        if depth > MAX_ACTION_DEPTH || self.work == 0 {
            return;
        }
        if let Object::Reference(id) = object
            && !self.seen_actions.insert(*id)
        {
            return;
        }
        let Some(resolved) = resolve(self.document, object) else {
            return;
        };
        match resolved {
            Object::Dictionary(dict) => self.action_dict(&dict, where_, depth),
            Object::Array(items) => {
                for item in &items {
                    self.action_object(item, where_, depth + 1);
                }
            }
            _ => {}
        }
    }

    fn action_dict(&mut self, dict: &Dictionary, where_: &str, depth: usize) {
        if self.work == 0 {
            return;
        }
        self.work -= 1;
        let action = dict
            .get(b"S")
            .and_then(|value| resolve_name(self.document, value));
        if let Some(action) = &action {
            if forbidden_action(self.part, action) {
                let name = String::from_utf8_lossy(action);
                self.push(
                    "pdfa-action",
                    action_clause(self.part),
                    format!(
                        "{where_}: action type /{name} is forbidden by {}",
                        label(self.part)
                    ),
                );
            }
            if action == b"Named" {
                let named = dict
                    .get(b"N")
                    .and_then(|value| resolve_name(self.document, value));
                if !named.as_deref().is_some_and(named_action_ok) {
                    let name = named.as_deref().map_or_else(
                        || "missing".to_owned(),
                        |n| format!("/{}", String::from_utf8_lossy(n)),
                    );
                    self.push(
                        "pdfa-action",
                        action_clause(self.part),
                        format!("{where_}: named action {name} is not one of the four permitted navigation actions"),
                    );
                }
            }
        }
        if let Some(next) = dict.get(b"Next") {
            self.action_object(next, where_, depth + 1);
        }
    }

    /// Check an `/AA` additional-actions dictionary. `catalog_like` marks the
    /// catalog, `page_like` marks a page dictionary.
    fn additional_actions(
        &mut self,
        object: &Object,
        where_: &str,
        catalog_like: bool,
        page_like: bool,
    ) {
        let Some(aa) = resolve_dict(self.document, object) else {
            return;
        };
        let clause = if is_pdfa4(self.part) {
            "6.6.3"
        } else if is_pdfa1(self.part) {
            "6.6.2"
        } else {
            "6.5.2"
        };
        if is_pdfa4(self.part) {
            for (key, _) in aa.iter() {
                if !matches!(key, b"E" | b"X" | b"D" | b"U" | b"Fo" | b"Bl") {
                    let key = String::from_utf8_lossy(key);
                    self.push(
                        "pdfa-action",
                        clause,
                        format!("{where_} /AA carries `/{key}`, which PDF/A-4 does not allow in an additional-actions dictionary"),
                    );
                }
            }
        } else if is_pdfa1(self.part) {
            if catalog_like {
                self.push(
                    "pdfa-action",
                    clause,
                    format!("{where_} carries an /AA additional-actions dictionary, which PDF/A-1 forbids"),
                );
            }
        } else if catalog_like || page_like {
            self.push(
                "pdfa-action",
                clause,
                format!(
                    "{where_} carries an /AA additional-actions dictionary, which {} forbids",
                    label(self.part)
                ),
            );
        }
        for (_, action) in aa.iter() {
            self.action_object(action, &format!("{where_} /AA"), 0);
        }
    }

    fn name_tree(&mut self, object: &Object, where_: &str, depth: usize) {
        if depth > MAX_ACTION_DEPTH || self.work == 0 {
            return;
        }
        let Some(node) = resolve_dict(self.document, object) else {
            return;
        };
        self.work -= 1;
        if let Some(names) = node.get(b"Names")
            && let Some(Object::Array(items)) = resolve(self.document, names)
        {
            let mut index = 1;
            while index < items.len() {
                self.action_object(&items[index], where_, 0);
                index += 2;
            }
        }
        if let Some(kids) = node.get(b"Kids")
            && let Some(Object::Array(items)) = resolve(self.document, kids)
        {
            for kid in &items {
                self.name_tree(kid, where_, depth + 1);
            }
        }
    }

    fn fields(&mut self, object: &Object, depth: usize) {
        if depth > MAX_ACTION_DEPTH || self.work == 0 {
            return;
        }
        let Some(Object::Array(items)) = resolve(self.document, object) else {
            return;
        };
        for item in &items {
            let Some(field) = resolve_dict(self.document, item) else {
                continue;
            };
            let where_ = "AcroForm field";
            if !is_pdfa1(self.part)
                && !is_pdfa4(self.part)
                && (field.contains_key(b"A") || field.contains_key(b"AA"))
            {
                self.push(
                    "pdfa-action",
                    "6.4.1",
                    format!("{where_} contains an /A or /AA key, which PDF/A-2/3 forbids"),
                );
            }
            if is_pdfa1(self.part) && field.contains_key(b"AA") {
                self.push(
                    "pdfa-action",
                    "6.6.2",
                    format!("{where_} carries an /AA additional-actions dictionary, which PDF/A-1 forbids"),
                );
            }
            if let Some(a) = field.get(b"A") {
                self.action_object(a, where_, 0);
            }
            if let Some(aa) = field.get(b"AA") {
                self.additional_actions(aa, where_, false, false);
            }
            if let Some(kids) = field.get(b"Kids") {
                self.fields(kids, depth + 1);
            }
        }
    }

    fn annotation(&mut self, dict: &Dictionary, where_: &str) {
        let subtype = dict
            .get(b"Subtype")
            .and_then(|value| resolve_name(self.document, value))
            .unwrap_or_default();
        let subtype_text = String::from_utf8_lossy(&subtype);
        let type_clause = if is_pdfa1(self.part) {
            "6.5.2"
        } else {
            "6.3.1"
        };
        if !annotation_type_allowed(self.part, &subtype) {
            self.push(
                "pdfa-annotation",
                type_clause,
                format!(
                    "{where_}: annotation subtype /{subtype_text} is not permitted by {}",
                    label(self.part)
                ),
            );
        }
        self.annotation_flags(dict, &subtype, where_);
        if is_pdfa1(self.part)
            && let Some(ca) = dict.get(b"CA")
        {
            let value = resolve(self.document, ca).and_then(|object| object.as_real());
            if !value.is_some_and(|value| (value - 1.0).abs() < 1e-9) {
                self.push(
                    "pdfa-annotation",
                    "6.5.3",
                    format!("{where_}: annotation /CA is not 1.0, which PDF/A-1 requires"),
                );
            }
        }
        let is_widget = subtype == b"Widget";
        if is_widget {
            if let Some(action) = dict.get(b"A") {
                let clause = if is_pdfa1(self.part) {
                    "6.6.1"
                } else {
                    "6.4.1"
                };
                self.push(
                    "pdfa-action",
                    clause,
                    format!(
                        "{where_}: Widget annotation carries an /A action, which {} forbids",
                        label(self.part)
                    ),
                );
                self.action_object(action, &format!("{where_} /A"), 0);
            }
        } else if let Some(action) = dict.get(b"A") {
            self.action_object(action, &format!("{where_} /A"), 0);
        }
        if let Some(aa) = dict.get(b"AA") {
            if is_widget && is_pdfa1(self.part) {
                self.push(
                    "pdfa-action",
                    "6.6.2",
                    format!("{where_}: Widget annotation carries an /AA additional-actions dictionary, which PDF/A-1 forbids"),
                );
            } else if is_widget && !is_pdfa4(self.part) {
                self.push(
                    "pdfa-action",
                    "6.4.1",
                    format!("{where_}: Widget annotation carries an /AA additional-actions dictionary, which {} forbids", label(self.part)),
                );
            } else {
                self.additional_actions(aa, where_, false, false);
            }
        }
    }

    fn annotation_flags(&mut self, dict: &Dictionary, subtype: &[u8], where_: &str) {
        let clause = if is_pdfa1(self.part) {
            "6.5.3"
        } else {
            "6.3.2"
        };
        let required = is_pdfa1(self.part) || subtype != b"Popup";
        let flags = dict
            .get(b"F")
            .and_then(|value| resolve(self.document, value))
            .and_then(|value| value.as_integer());
        let Some(flags) = flags else {
            if required {
                self.push(
                    "pdfa-annotation",
                    clause,
                    format!("{where_}: annotation has no /F flags key"),
                );
            }
            return;
        };
        let forbidden_bits = if is_pdfa1(self.part) {
            1 | 2 | 32
        } else {
            1 | 2 | 32 | 64
        };
        if flags & 4 == 0 || flags & forbidden_bits != 0 {
            let extra = if is_pdfa1(self.part) {
                "Hidden, Invisible and NoView"
            } else {
                "Hidden, Invisible, ToggleNoView and NoView"
            };
            self.push(
                "pdfa-annotation",
                clause,
                format!("{where_}: /F={flags} must set Print (bit 3) and clear {extra}"),
            );
        }
    }
}
