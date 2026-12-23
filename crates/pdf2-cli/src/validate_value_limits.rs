//! PDF/A implementation-limit clauses on object values: integer and real
//! ranges, string and name lengths, PDF/A-1 collection capacities, the
//! indirect-object ceiling and DeviceN component counts
//! (ISO 19005-1 §6.1.12; ISO 19005-2/3 §6.1.13).
//!
//! Every indirect object is visited under the document's object limit and a
//! value-node budget; direct arrays and dictionaries are walked to a fixed
//! depth and indirect references are not followed recursively, so cycles and
//! huge graphs terminate. `q`/`Q` nesting and page-boundary limits live in
//! `validate_limits.rs` and are not repeated here.

use pdf2::{Dictionary, Document, Object, XrefEntry};

use crate::validate::Finding;

const MAX_XREF_OBJECTS: usize = 65_536;
const MAX_VALUE_DEPTH: usize = 16;
const MAX_VALUE_NODES: usize = 1_000_000;
const MAX_FINDINGS: usize = 256;
const MAX_INDIRECT_OBJECTS: u64 = 8_388_607;

const INT_MIN: i64 = -2_147_483_648;
const INT_MAX: i64 = 2_147_483_647;
const MAX_NAME: usize = 127;

struct Limits {
    max_real: f64,
    min_nonzero_real: Option<f64>,
    max_string: usize,
    max_array: Option<usize>,
    max_dict: Option<usize>,
    max_devicen: usize,
}

fn limits(part: &[u8]) -> Limits {
    if part == b"1" {
        Limits {
            max_real: 32_767.0,
            min_nonzero_real: None,
            max_string: 65_535,
            max_array: Some(8_191),
            max_dict: Some(4_095),
            max_devicen: 8,
        }
    } else {
        Limits {
            max_real: 3.403e38,
            min_nonzero_real: Some(1.175e-38),
            max_string: 32_767,
            max_array: None,
            max_dict: None,
            max_devicen: 32,
        }
    }
}

fn clause(part: &[u8]) -> &'static str {
    if part == b"1" { "6.1.12" } else { "6.1.13" }
}

fn label(part: &[u8]) -> &'static str {
    match part {
        b"1" => "PDF/A-1",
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

fn resolve_name(document: &Document, object: &Object) -> Option<Vec<u8>> {
    match resolve(document, object)? {
        Object::Name(name) => Some(name),
        _ => None,
    }
}

struct Walker<'a> {
    document: &'a Document,
    part: &'a [u8],
    limits: Limits,
    findings: Vec<Finding>,
    nodes: usize,
}

impl Walker<'_> {
    fn push(&mut self, detail: String) {
        if self.findings.len() < MAX_FINDINGS {
            self.findings.push(Finding {
                check: "pdfa-value-limits",
                clause: clause(self.part),
                detail,
            });
        }
    }

    fn walk(&mut self, object: &Object, where_: &str, depth: usize) {
        if depth > MAX_VALUE_DEPTH || self.nodes == 0 || self.findings.len() >= MAX_FINDINGS {
            return;
        }
        self.nodes -= 1;
        match object {
            Object::Integer(value) => {
                if *value < INT_MIN || *value > INT_MAX {
                    self.push(format!(
                        "{where_} has integer {value}; {} limits integers to {INT_MIN}..={INT_MAX}",
                        label(self.part)
                    ));
                }
            }
            Object::Real(value) => {
                let magnitude = value.abs();
                if !value.is_finite() || magnitude > self.limits.max_real {
                    self.push(format!(
                        "{where_} has real {value}; {} limits the absolute value to {}",
                        label(self.part),
                        self.limits.max_real
                    ));
                } else if let Some(minimum) = self.limits.min_nonzero_real
                    && *value != 0.0
                    && magnitude < minimum
                {
                    self.push(format!(
                        "{where_} has non-zero real {value}; {} forbids real values closer to zero than {minimum}",
                        label(self.part)
                    ));
                }
            }
            Object::String(text) => {
                let length = text.as_bytes().len();
                if length > self.limits.max_string {
                    self.push(format!(
                        "{where_} has a string of {length} bytes; {} limits strings to {} bytes",
                        label(self.part),
                        self.limits.max_string
                    ));
                }
            }
            Object::Name(name) => {
                if name.len() > MAX_NAME {
                    self.push(format!(
                        "{where_} has a name of {} bytes; {} limits names to {MAX_NAME} bytes",
                        name.len(),
                        label(self.part)
                    ));
                }
            }
            Object::Array(items) => {
                if let Some(maximum) = self.limits.max_array
                    && items.len() > maximum
                {
                    self.push(format!(
                        "{where_} has an array of {} elements; {} limits arrays to {maximum} elements",
                        items.len(),
                        label(self.part)
                    ));
                }
                let kind = items
                    .first()
                    .and_then(|item| resolve_name(self.document, item));
                if kind.as_deref() == Some(b"DeviceN")
                    && let Some(Object::Array(colorants)) =
                        items.get(1).and_then(|item| resolve(self.document, item))
                    && colorants.len() > self.limits.max_devicen
                {
                    self.push(format!(
                        "{where_} has a DeviceN colour space with {} colorants; {} limits DeviceN to {} components",
                        colorants.len(),
                        label(self.part),
                        self.limits.max_devicen
                    ));
                }
                for item in items {
                    self.walk(item, where_, depth + 1);
                }
            }
            Object::Dictionary(dict) => self.walk_dict(dict, where_, depth),
            Object::Stream(stream) => self.walk_dict(stream.dict(), where_, depth),
            Object::Null | Object::Boolean(_) | Object::Reference(_) => {}
        }
    }

    fn walk_dict(&mut self, dict: &Dictionary, where_: &str, depth: usize) {
        if let Some(maximum) = self.limits.max_dict
            && dict.len() > maximum
        {
            self.push(format!(
                "{where_} has a dictionary of {} entries; {} limits dictionaries to {maximum} entries",
                dict.len(),
                label(self.part)
            ));
        }
        for (_, value) in dict.iter() {
            self.walk(value, where_, depth + 1);
        }
    }
}

/// Run the object-value implementation-limit clauses for the PDF/A part named
/// by `part` (PDF/A-1/2/3; PDF/A-4 has no such clause here).
pub(crate) fn value_limit_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part == b"4" {
        return Vec::new();
    }
    let mut walker = Walker {
        document,
        part,
        limits: limits(part),
        findings: Vec::new(),
        nodes: MAX_VALUE_NODES,
    };
    let highest = document.xref().keys().copied().max().unwrap_or(0);
    if u64::from(highest) > MAX_INDIRECT_OBJECTS {
        walker.push(format!(
            "the cross-reference reaches object number {highest}; {} limits a file to {MAX_INDIRECT_OBJECTS} indirect objects",
            label(part)
        ));
    }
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
            walker.walk(&object, &format!("object {number}"), 0);
        }
    }
    walker.findings
}
