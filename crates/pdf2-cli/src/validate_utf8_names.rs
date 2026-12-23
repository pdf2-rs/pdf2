//! PDF/A UTF-8 name clauses: font names, Separation/DeviceN colourant names and
//! structure type names, after `#xx` expansion, must be valid UTF-8
//! (ISO 19005-2/3 §6.1.8; ISO 19005-4 §6.1.7).
//!
//! Every indirect object is inspected under the document's object limit and a
//! value-node budget; direct arrays and dictionaries are walked to a fixed
//! depth and indirect references are not followed recursively, so a cycle
//! cannot make the check loop. Findings stop at [`MAX_FINDINGS`], so a file
//! repeating an invalid name cannot grow the report without bound.

use pdf2::{Dictionary, Document, Object, XrefEntry};

use crate::validate::Finding;

const MAX_XREF_OBJECTS: usize = 65_536;
const MAX_VALUE_DEPTH: usize = 16;
const MAX_VALUE_NODES: usize = 1_000_000;
const MAX_FINDINGS: usize = 256;

fn clause(part: &[u8]) -> &'static str {
    if part == b"4" { "6.1.7" } else { "6.1.8" }
}

fn label(part: &[u8]) -> &'static str {
    match part {
        b"2" => "PDF/A-2",
        b"3" => "PDF/A-3",
        _ => "PDF/A-4",
    }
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

fn resolve_name(document: &Document, object: &Object) -> Option<Vec<u8>> {
    match resolve(document, object)? {
        Object::Name(name) => Some(name),
        _ => None,
    }
}

struct Walker<'a> {
    document: &'a Document,
    part: &'a [u8],
    findings: Vec<Finding>,
    nodes: usize,
}

impl Walker<'_> {
    fn check_name(&mut self, name: &[u8], what: &str) {
        if self.findings.len() >= MAX_FINDINGS {
            return;
        }
        if core::str::from_utf8(name).is_err() {
            let display = String::from_utf8_lossy(name);
            self.findings.push(Finding {
                check: "pdfa-utf8-names",
                clause: clause(self.part),
                detail: format!(
                    "{what} `/{display}` is not a valid UTF-8 name; {} requires UTF-8 name sequences",
                    label(self.part)
                ),
            });
        }
    }

    fn walk_object(&mut self, object: &Object, depth: usize) {
        if depth > MAX_VALUE_DEPTH || self.nodes == 0 || self.findings.len() >= MAX_FINDINGS {
            return;
        }
        self.nodes -= 1;
        match object {
            Object::Dictionary(dict) => self.walk_dict(dict, depth),
            Object::Stream(stream) => self.walk_dict(stream.dict(), depth),
            Object::Array(items) => {
                let kind = items
                    .first()
                    .and_then(|item| resolve_name(self.document, item));
                match kind.as_deref() {
                    Some(b"Separation") => {
                        if let Some(name) = items
                            .get(1)
                            .and_then(|item| resolve_name(self.document, item))
                        {
                            self.check_name(&name, "Separation colorant name");
                        }
                    }
                    Some(b"DeviceN") => {
                        if let Some(Object::Array(names)) =
                            items.get(1).and_then(|item| resolve(self.document, item))
                        {
                            for item in &names {
                                if self.findings.len() >= MAX_FINDINGS {
                                    break;
                                }
                                if let Some(name) = resolve_name(self.document, item) {
                                    self.check_name(&name, "DeviceN colorant name");
                                }
                            }
                        }
                    }
                    _ => {}
                }
                for item in items {
                    if self.findings.len() >= MAX_FINDINGS {
                        break;
                    }
                    self.walk_object(item, depth + 1);
                }
            }
            _ => {}
        }
    }

    fn walk_dict(&mut self, dict: &Dictionary, depth: usize) {
        if self.findings.len() >= MAX_FINDINGS {
            return;
        }
        if let Some(name) = dict
            .get(b"BaseFont")
            .and_then(|value| resolve_name(self.document, value))
        {
            self.check_name(&name, "font /BaseFont");
        }
        if let Some(name) = dict
            .get(b"FontName")
            .and_then(|value| resolve_name(self.document, value))
        {
            self.check_name(&name, "font descriptor /FontName");
        }
        let is_struct_elem = dict
            .get(b"Type")
            .and_then(|value| resolve_name(self.document, value))
            .as_deref()
            == Some(b"StructElem");
        if is_struct_elem
            && let Some(name) = dict
                .get(b"S")
                .and_then(|value| resolve_name(self.document, value))
        {
            self.check_name(&name, "structure type /S");
        }
        if let Some(role_map) = dict
            .get(b"RoleMap")
            .and_then(|value| resolve_dict(self.document, value))
        {
            for (key, value) in role_map.iter() {
                if self.findings.len() >= MAX_FINDINGS {
                    break;
                }
                self.check_name(key, "role-map source type");
                if let Some(target) = resolve_name(self.document, value) {
                    self.check_name(&target, "role-map target type");
                }
            }
        }
        if let Some(colorants) = dict
            .get(b"Colorants")
            .and_then(|value| resolve_dict(self.document, value))
        {
            for (key, _) in colorants.iter() {
                if self.findings.len() >= MAX_FINDINGS {
                    break;
                }
                self.check_name(key, "Colorants dictionary key");
            }
        }
        for (_, value) in dict.iter() {
            if self.findings.len() >= MAX_FINDINGS {
                break;
            }
            self.walk_object(value, depth + 1);
        }
    }
}

/// Run the UTF-8 name clause for the PDF/A part named by `part`.
pub(crate) fn utf8_name_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part == b"1" {
        return Vec::new();
    }
    let mut walker = Walker {
        document,
        part,
        findings: Vec::new(),
        nodes: MAX_VALUE_NODES,
    };
    let limit = document.object_limit().min(MAX_XREF_OBJECTS);
    let mut scanned = 0_usize;
    for (number, entry) in document.xref() {
        if *number == 0 || matches!(entry, XrefEntry::Free { .. }) {
            continue;
        }
        if scanned >= limit {
            break;
        }
        scanned += 1;
        if let Ok(object) = document.get_object_by_number(*number) {
            walker.walk_object(&object, 0);
        }
    }
    walker.findings
}
