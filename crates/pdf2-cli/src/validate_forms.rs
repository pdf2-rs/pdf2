//! PDF/A annotation appearance and interactive-form clauses: required `/AP`
//! appearance dictionaries, the `/AP` key set and `/N` appearance kind, and the
//! AcroForm/catalog keys PDF/A forbids.
//!
//! Every walk is bounded: annotation arrays stop at [`MAX_ANNOTATIONS`], field
//! `/Parent` chains at [`MAX_PARENT_DEPTH`] with a visited set, and appearance
//! state dictionaries are checked without recursing into the streams they
//! name.

use pdf2::{Dictionary, Document, Object};
use std::collections::BTreeSet;

use crate::validate::Finding;

const MAX_ANNOTATIONS: usize = 4096;
const MAX_PARENT_DEPTH: usize = 32;
const MAX_STATE_ENTRIES: usize = 256;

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

/// Run the annotation-appearance and interactive-form clauses for the PDF/A
/// part named by `part` (`b"1"`, `b"2"`, `b"3"` or `b"4"`).
pub(crate) fn form_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let mut findings = annotation_appearance_rules(document, part);
    findings.extend(form_dictionary_rules(document, part));
    findings
}

fn annotation_appearance_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    let mut seen_annots = BTreeSet::new();
    for (page_index, page) in pages.iter().enumerate() {
        let Some(id) = page.id else {
            continue;
        };
        let Ok(Object::Dictionary(dict)) = document.get_object(id) else {
            continue;
        };
        let Some(annots) = dict.get(b"Annots") else {
            continue;
        };
        let Some(Object::Array(items)) = resolve(document, annots) else {
            continue;
        };
        for (annot_index, item) in items.iter().take(MAX_ANNOTATIONS).enumerate() {
            if let Object::Reference(id) = item
                && !seen_annots.insert(*id)
            {
                continue;
            }
            let Some(annot) = resolve_dict(document, item) else {
                continue;
            };
            let where_ = format!("page {page_index} annotation {annot_index}");
            check_annotation(document, part, &annot, &where_, &mut findings);
        }
    }
    findings
}

fn check_annotation(
    document: &Document,
    part: &[u8],
    annot: &Dictionary,
    where_: &str,
    findings: &mut Vec<Finding>,
) {
    let subtype = annot
        .get(b"Subtype")
        .and_then(|value| resolve_name(document, value))
        .unwrap_or_default();
    let is_widget = subtype == b"Widget";
    let missing_ap_clause = if is_pdfa1(part) { "6.9" } else { "6.3.3" };
    let appearance_clause = if is_pdfa1(part) { "6.5.3" } else { "6.3.3" };
    let ap_key = annot.get(b"AP");
    let ap_object = ap_key.and_then(|value| resolve(document, value));
    if ap_key.is_none() || matches!(&ap_object, Some(Object::Null)) {
        if is_pdfa1(part) {
            if is_widget {
                findings.push(Finding {
                    check: "pdfa-appearance",
                    clause: missing_ap_clause,
                    detail: format!(
                        "{where_}: Widget annotation has no /AP appearance dictionary, which {} requires for every form field",
                        label(part)
                    ),
                });
            }
        } else if !appearance_exempt(document, part, &subtype, annot) {
            findings.push(Finding {
                check: "pdfa-appearance",
                clause: missing_ap_clause,
                detail: format!(
                    "{where_}: annotation has no /AP appearance dictionary, which {} requires",
                    label(part)
                ),
            });
        }
        return;
    }
    let Some(as_dict) = ap_object.and_then(|object| object.as_dict().cloned()) else {
        findings.push(Finding {
            check: "pdfa-appearance",
            clause: appearance_clause,
            detail: format!("{where_}: /AP is not an appearance dictionary"),
        });
        return;
    };
    for (key, _) in as_dict.iter() {
        if key != b"N" {
            let key = String::from_utf8_lossy(key);
            findings.push(Finding {
                check: "pdfa-appearance",
                clause: appearance_clause,
                detail: format!(
                    "{where_}: /AP carries `/{key}`; {} allows only the /N normal appearance",
                    label(part)
                ),
            });
        }
    }
    let Some(normal) = as_dict.get(b"N") else {
        findings.push(Finding {
            check: "pdfa-appearance",
            clause: appearance_clause,
            detail: format!(
                "{where_}: /AP has no /N normal appearance, which {} requires",
                label(part)
            ),
        });
        return;
    };
    let resolved = resolve(document, normal);
    let is_button = is_widget && effective_field_type(document, annot).as_deref() == Some(b"Btn");
    if is_button {
        let valid = match &resolved {
            Some(Object::Dictionary(states)) => {
                !states.is_empty()
                    && states.iter().take(MAX_STATE_ENTRIES).all(|(_, value)| {
                        matches!(resolve(document, value), Some(Object::Stream(_)))
                    })
            }
            _ => false,
        };
        if !valid {
            findings.push(Finding {
                check: "pdfa-appearance",
                clause: appearance_clause,
                detail: format!(
                    "{where_}: Widget button annotation /AP /N must be an appearance state dictionary whose entries are streams"
                ),
            });
        }
    } else if !matches!(resolved, Some(Object::Stream(_))) {
        findings.push(Finding {
            check: "pdfa-appearance",
            clause: appearance_clause,
            detail: format!("{where_}: /AP /N must be an appearance stream"),
        });
    }
}

/// Whether an annotation may omit `/AP`: a zero-area `/Rect`, or a Popup or
/// Link (and Projection in PDF/A-4).
fn appearance_exempt(document: &Document, part: &[u8], subtype: &[u8], annot: &Dictionary) -> bool {
    if matches!(subtype, b"Link" | b"Popup") || (is_pdfa4(part) && subtype == b"Projection") {
        return true;
    }
    zero_area_rect(document, annot)
}

fn zero_area_rect(document: &Document, annot: &Dictionary) -> bool {
    let Some(Object::Array(rect)) = annot
        .get(b"Rect")
        .and_then(|value| resolve(document, value))
    else {
        return false;
    };
    if rect.len() != 4 {
        return false;
    }
    let coordinate =
        |index: usize| resolve(document, &rect[index]).and_then(|object| object.as_real());
    matches!(
        (
            coordinate(0),
            coordinate(1),
            coordinate(2),
            coordinate(3)
        ),
        (Some(x0), Some(y0), Some(x1), Some(y1))
            if (x0 - x1).abs() < 1e-9 || (y0 - y1).abs() < 1e-9
    )
}

/// The effective `/FT` of a field dictionary merged with or named by a Widget
/// annotation: its own `/FT`, else the nearest `/Parent` carrying one.
fn effective_field_type(document: &Document, annot: &Dictionary) -> Option<Vec<u8>> {
    if let Some(ft) = annot
        .get(b"FT")
        .and_then(|value| resolve_name(document, value))
    {
        return Some(ft);
    }
    let mut visited = BTreeSet::new();
    let mut next = annot.get(b"Parent").cloned();
    for _ in 0..MAX_PARENT_DEPTH {
        let object = next?;
        if let Object::Reference(id) = object
            && !visited.insert(id)
        {
            return None;
        }
        let parent = resolve(document, &object)?;
        let parent = parent.as_dict()?.clone();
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

fn form_dictionary_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    let Ok(catalog) = document.catalog_dict() else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    if let Some(acroform) = catalog.get(b"AcroForm")
        && let Some(acroform) = resolve_dict(document, acroform)
    {
        if let Some(value) = acroform.get(b"NeedAppearances")
            && !matches!(
                resolve(document, value),
                Some(Object::Boolean(false) | Object::Null)
            )
        {
            let clause = if is_pdfa1(part) { "6.9" } else { "6.4.1" };
            findings.push(Finding {
                check: "pdfa-form",
                clause,
                detail: format!(
                    "the AcroForm dictionary sets /NeedAppearances, which {} requires to be absent or false",
                    label(part)
                ),
            });
        }
        if !is_pdfa1(part)
            && let Some(value) = acroform.get(b"XFA")
            && !matches!(resolve(document, value), Some(Object::Null))
        {
            findings.push(Finding {
                check: "pdfa-form",
                clause: "6.4.2",
                detail: format!(
                    "the AcroForm dictionary carries an /XFA entry, which {} forbids",
                    label(part)
                ),
            });
        }
    }
    if !is_pdfa1(part)
        && let Some(value) = catalog.get(b"NeedsRendering")
        && !matches!(
            resolve(document, value),
            Some(Object::Boolean(false) | Object::Null)
        )
    {
        findings.push(Finding {
            check: "pdfa-form",
            clause: "6.4.2",
            detail: format!(
                "the catalog sets /NeedsRendering, which {} forbids",
                label(part)
            ),
        });
    }
    findings
}
