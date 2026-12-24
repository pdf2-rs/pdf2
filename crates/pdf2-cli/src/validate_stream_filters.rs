//! PDF 2.0 stream dictionary filter clause (ISO 32000-2 §7.3.8.2).
//!
//! A stream dictionary's `/Filter` shall be a filter name or a non-empty array
//! of filter names, and `/DecodeParms` shall be null, a dictionary, or an
//! array of null/dictionary entries matching an array `/Filter` in length.
//! The object scan is bounded by the document's object limit and a fixed cap.

use pdf2::{Dictionary, Document, Object, XrefEntry};

use crate::validate::Finding;

const CHECK: &str = "pdf2-stream-filter";
const CLAUSE: &str = "7.3.8.2";
const MAX_OBJECTS: usize = 65_536;

fn resolve(document: &Document, object: &Object) -> Option<Object> {
    match object {
        Object::Reference(id) => document.get_object(*id).ok(),
        other => Some(other.clone()),
    }
}

fn check_stream(document: &Document, number: u32, dict: &Dictionary, findings: &mut Vec<Finding>) {
    let mut filter_count = None;
    if let Some(filter) = dict.get(b"Filter") {
        match resolve(document, filter) {
            Some(Object::Name(_)) => filter_count = Some(1),
            Some(Object::Array(items)) if !items.is_empty() => {
                let mut valid = true;
                for (index, item) in items.iter().enumerate() {
                    if !matches!(resolve(document, item), Some(Object::Name(_))) {
                        valid = false;
                        findings.push(Finding {
                            check: CHECK,
                            clause: CLAUSE,
                            detail: format!(
                                "stream object {number}: /Filter entry {index} is not a filter name"
                            ),
                        });
                    }
                }
                if valid {
                    filter_count = Some(items.len());
                }
            }
            Some(Object::Array(_)) => findings.push(Finding {
                check: CHECK,
                clause: CLAUSE,
                detail: format!(
                    "stream object {number}: /Filter is an empty array; it must name a filter"
                ),
            }),
            Some(_) => findings.push(Finding {
                check: CHECK,
                clause: CLAUSE,
                detail: format!(
                    "stream object {number}: /Filter is not a filter name or an array of names"
                ),
            }),
            None => findings.push(Finding {
                check: CHECK,
                clause: CLAUSE,
                detail: format!("stream object {number}: /Filter does not resolve"),
            }),
        }
    }
    if let Some(parms) = dict.get(b"DecodeParms") {
        match resolve(document, parms) {
            Some(Object::Null | Object::Dictionary(_)) => {}
            Some(Object::Array(items)) => {
                for (index, item) in items.iter().enumerate() {
                    if !matches!(
                        resolve(document, item),
                        Some(Object::Null | Object::Dictionary(_))
                    ) {
                        findings.push(Finding {
                            check: CHECK,
                            clause: CLAUSE,
                            detail: format!(
                                "stream object {number}: /DecodeParms entry {index} is not null or a dictionary"
                            ),
                        });
                    }
                }
                if let Some(count) = filter_count
                    && items.len() != count
                {
                    findings.push(Finding {
                        check: CHECK,
                        clause: CLAUSE,
                        detail: format!(
                            "stream object {number}: /DecodeParms has {} entries but /Filter names {count} filters",
                            items.len()
                        ),
                    });
                }
            }
            Some(_) => findings.push(Finding {
                check: CHECK,
                clause: CLAUSE,
                detail: format!(
                    "stream object {number}: /DecodeParms is not null, a dictionary or an array"
                ),
            }),
            None => findings.push(Finding {
                check: CHECK,
                clause: CLAUSE,
                detail: format!("stream object {number}: /DecodeParms does not resolve"),
            }),
        }
    }
}

/// Run the stream dictionary filter clause.
pub(crate) fn stream_filter_rules(document: &Document) -> Vec<Finding> {
    let limit = document.object_limit().min(MAX_OBJECTS);
    let mut scanned = 0_usize;
    let mut findings = Vec::new();
    for (number, entry) in document.xref() {
        if *number == 0 || matches!(entry, XrefEntry::Free { .. }) {
            continue;
        }
        if scanned >= limit {
            break;
        }
        scanned += 1;
        let Ok(Object::Stream(stream)) = document.get_object_by_number(*number) else {
            continue;
        };
        check_stream(document, *number, stream.dict(), &mut findings);
    }
    findings
}
