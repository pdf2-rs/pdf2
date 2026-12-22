//! PDF/A embedded-file clauses: PDF/A-1's `/Names` and `/EF` ban
//! (`pdfa-embedded-files`), and PDF/A-2/3/4 file specification metadata
//! (`pdfa-embedded-file`) for every `/Filespec` reached from
//! `/Names /EmbeddedFiles`, catalog/page `/AF` or an annotation `/FS`.

use pdf2::{Dictionary, Document, Object, ObjectId, XrefEntry};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_TREE_DEPTH: usize = 32;
const MAX_TREE_NODES: usize = 1024;
const MAX_ENTRIES: usize = 4096;
const MAX_ASSOCIATION_OBJECTS: usize = 65_536;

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

fn clause(part: &[u8]) -> &'static str {
    if part == b"4" { "6.9" } else { "6.8" }
}

fn label(part: &[u8]) -> &'static str {
    match part {
        b"1" => "PDF/A-1",
        b"2" => "PDF/A-2",
        b"3" => "PDF/A-3",
        _ => "PDF/A-4",
    }
}

/// Run the embedded-file clauses for the PDF/A part named by `part`.
pub(crate) fn embedded_file_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let mut walker = Walker {
        document,
        part,
        findings: Vec::new(),
        seen_specs: BTreeSet::new(),
        seen_tree: BTreeSet::new(),
        budget: MAX_TREE_NODES,
    };
    if let Ok(catalog) = document.catalog_dict() {
        if let Some(names) = catalog.get(b"Names")
            && let Some(names) = resolve_dict(document, names)
            && let Some(tree) = names.get(b"EmbeddedFiles")
        {
            if part == b"1" {
                walker.findings.push(Finding {
                    check: "pdfa-embedded-files",
                    clause: "6.1.11",
                    detail:
                        "the catalog /Names dictionary has an /EmbeddedFiles entry, which PDF/A-1b forbids"
                            .into(),
                });
            }
            walker.name_tree(tree, "catalog /Names /EmbeddedFiles", 0);
        }
        if let Some(af) = catalog.get(b"AF") {
            walker.af_array(af, "catalog /AF");
        }
    }
    if let Ok(pages) = document.pages() {
        for (index, page) in pages.iter().enumerate() {
            let Some(id) = page.id else {
                continue;
            };
            let Ok(Object::Dictionary(dict)) = document.get_object(id) else {
                continue;
            };
            if let Some(af) = dict.get(b"AF") {
                walker.af_array(af, &format!("page {index} /AF"));
            }
            if let Some(annots) = dict.get(b"Annots")
                && let Some(Object::Array(items)) = resolve(document, annots)
            {
                for (annot_index, item) in items.iter().take(MAX_ENTRIES).enumerate() {
                    let Some(annot) = resolve_dict(document, item) else {
                        continue;
                    };
                    if let Some(fs) = annot.get(b"FS") {
                        walker
                            .spec_object(fs, &format!("page {index} annotation {annot_index} /FS"));
                    }
                }
            }
        }
    }
    if part == b"3" {
        let mut findings = walker.findings;
        findings.extend(association_rules(document));
        return findings;
    }
    walker.findings
}

/// ISO 19005-3 §6.8 rule 6.8-4: every embedded file (a file specification with
/// `/EF`) shall be associated with the document or one of its parts via an
/// `/AF` array on the catalog, a page, a structure element, an XObject or a
/// marked-content property dictionary.
///
/// The scan is bounded by [`MAX_ASSOCIATION_OBJECTS`] and the document's own
/// object limit; association targets are collected from every `/AF` array in
/// the live object table so a conforming association location is not rejected
/// merely because this reader does not walk that particular object graph.
fn association_rules(document: &Document) -> Vec<Finding> {
    let limit = document.object_limit().min(MAX_ASSOCIATION_OBJECTS);
    let mut scanned = 0_usize;
    let mut associated = BTreeSet::new();
    let mut specs = Vec::new();
    for (number, entry) in document.xref() {
        if *number == 0 || matches!(entry, XrefEntry::Free { .. }) {
            continue;
        }
        if scanned >= limit {
            break;
        }
        scanned += 1;
        let Ok(object) = document.get_object_by_number(*number) else {
            continue;
        };
        let dict = match &object {
            Object::Dictionary(dict) => Some(dict),
            Object::Stream(stream) => Some(stream.dict()),
            _ => None,
        };
        let Some(dict) = dict else {
            continue;
        };
        if let Some(af) = dict.get(b"AF")
            && let Some(Object::Array(items)) = resolve(document, af)
        {
            for item in items.iter().take(MAX_ENTRIES) {
                if let Object::Reference(id) = item {
                    associated.insert(*id);
                }
            }
        }
        if dict.contains_key(b"EF") {
            let generation = match entry {
                XrefEntry::InUse { generation, .. } => *generation,
                _ => 0,
            };
            specs.push((ObjectId::new(*number, generation), *number));
        }
    }
    let mut findings = Vec::new();
    for (id, number) in specs {
        if associated.contains(&id) {
            continue;
        }
        findings.push(Finding {
            check: "pdfa-embedded-association",
            clause: "6.8",
            detail: format!(
                "file specification object {number} carries /EF but is not associated from any /AF array; PDF/A-3 requires every embedded file to be associated with the document or a part of it"
            ),
        });
    }
    findings
}

struct Walker<'a> {
    document: &'a Document,
    part: &'a [u8],
    findings: Vec<Finding>,
    seen_specs: BTreeSet<ObjectId>,
    seen_tree: BTreeSet<ObjectId>,
    budget: usize,
}

impl Walker<'_> {
    fn spec_object(&mut self, object: &Object, where_: &str) {
        if let Object::Reference(id) = object
            && !self.seen_specs.insert(*id)
        {
            return;
        }
        let Some(spec) = resolve_dict(self.document, object) else {
            return;
        };
        self.check_spec(&spec, where_);
    }

    fn af_array(&mut self, object: &Object, where_: &str) {
        let Some(Object::Array(items)) = resolve(self.document, object) else {
            return;
        };
        for item in items.iter().take(MAX_ENTRIES) {
            self.spec_object(item, where_);
        }
    }

    fn name_tree(&mut self, object: &Object, where_: &str, depth: usize) {
        if depth > MAX_TREE_DEPTH || self.budget == 0 {
            return;
        }
        if let Object::Reference(id) = object
            && !self.seen_tree.insert(*id)
        {
            return;
        }
        self.budget -= 1;
        let Some(node) = resolve_dict(self.document, object) else {
            return;
        };
        if let Some(names) = node.get(b"Names")
            && let Some(Object::Array(items)) = resolve(self.document, names)
        {
            let mut index = 1;
            while index < items.len() {
                self.spec_object(&items[index], where_);
                index += 2;
            }
        }
        if let Some(kids) = node.get(b"Kids")
            && let Some(Object::Array(items)) = resolve(self.document, kids)
        {
            for kid in items.iter().take(MAX_ENTRIES) {
                self.name_tree(kid, where_, depth + 1);
            }
        }
    }

    fn push(&mut self, clause: &'static str, detail: String) {
        self.findings.push(Finding {
            check: "pdfa-embedded-file",
            clause,
            detail,
        });
    }

    fn check_spec(&mut self, spec: &Dictionary, where_: &str) {
        if self.part == b"1" {
            if spec.contains_key(b"EF") {
                self.findings.push(Finding {
                    check: "pdfa-embedded-files",
                    clause: "6.1.11",
                    detail: format!(
                        "{where_}: file specification carries an /EF embedded-file dictionary, which PDF/A-1 forbids"
                    ),
                });
            }
            return;
        }
        let clause = clause(self.part);
        let has_f = spec
            .get(b"F")
            .and_then(|value| resolve(self.document, value))
            .is_some_and(
                |value| matches!(value, Object::String(text) if !text.as_bytes().is_empty()),
            );
        let has_uf = spec
            .get(b"UF")
            .and_then(|value| resolve(self.document, value))
            .is_some_and(
                |value| matches!(value, Object::String(text) if !text.as_bytes().is_empty()),
            );
        if !has_f || !has_uf {
            self.push(
                clause,
                format!(
                    "{where_}: embedded file specification lacks a non-empty /F or /UF name, which {} requires",
                    label(self.part)
                ),
            );
        }
        if self.part != b"2" {
            let relationship = spec
                .get(b"AFRelationship")
                .and_then(|value| resolve_name(self.document, value));
            if relationship.as_deref().is_none_or(|name| name.is_empty()) {
                self.push(
                    clause,
                    format!(
                        "{where_}: embedded file specification has no /AFRelationship name, which {} requires",
                        label(self.part)
                    ),
                );
            }
        }
        if self.part == b"3" || self.part == b"4" {
            let Some(ef) = spec.get(b"EF") else {
                self.push(
                    clause,
                    format!("{where_}: embedded file specification has no /EF dictionary"),
                );
                return;
            };
            let Some(ef) = resolve_dict(self.document, ef) else {
                self.push(
                    clause,
                    format!("{where_}: embedded file /EF is not a dictionary"),
                );
                return;
            };
            let mut seen_streams = BTreeSet::new();
            for (key, value) in ef.iter() {
                if let Object::Reference(id) = value
                    && !seen_streams.insert(*id)
                {
                    continue;
                }
                let Some(Object::Stream(stream)) = resolve(self.document, value) else {
                    continue;
                };
                let mime = stream
                    .dict()
                    .get(b"Subtype")
                    .and_then(|value| resolve_name(self.document, value));
                if !mime.as_deref().is_some_and(is_mime_type) {
                    let key = String::from_utf8_lossy(key);
                    self.push(
                        clause,
                        format!(
                            "{where_}: embedded file stream /{key} has no valid MIME /Subtype name"
                        ),
                    );
                }
            }
        }
    }
}

/// Whether a PDF name looks like a MIME type (`type/subtype`, printable ASCII).
fn is_mime_type(name: &[u8]) -> bool {
    let Some(slash) = name.iter().position(|byte| *byte == b'/') else {
        return false;
    };
    if slash == 0 || slash + 1 == name.len() || name[slash + 1..].contains(&b'/') {
        return false;
    }
    name.iter().all(|byte| (33..=126).contains(byte))
}
