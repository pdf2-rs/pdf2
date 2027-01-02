//! PDF 2.0 annotation flags clause (ISO 32000-2 §12.5.3, Table 167).
//!
//! An annotation's `/F` entry, when present, is an unsigned 32-bit integer
//! whose bits 1–10 have defined meanings (Invisible through LockedContents).
//! Bits 11–32 are reserved and shall not be set; an `/F` that sets any of them
//! is a finding. Indirect `/F` values resolve through the document and
//! annotation arrays are capped, with indirect annotations visited once.

use pdf2::{Document, Object};
use std::collections::BTreeSet;

use super::{MAX_ANNOTATIONS, resolve, resolve_dict};
use crate::validate::Finding;

const CHECK: &str = "pdf2-annotation-flags";
const CLAUSE: &str = "12.5.3";
/// Bits 1–10 are defined by Table 167; every higher bit is reserved.
const DEFINED_BITS: i64 = (1 << 10) - 1;

fn push(findings: &mut Vec<Finding>, where_: &str, detail: String) {
    findings.push(Finding {
        check: CHECK,
        clause: CLAUSE,
        detail: format!("{where_}: {detail}"),
    });
}

/// The reserved bit positions set in `flags`, as a comma-separated list.
fn reserved_bits(flags: i64) -> String {
    let mut bits = Vec::new();
    for bit in 11u32..=64 {
        if flags & (1i64 << (bit - 1)) != 0 {
            bits.push(bit.to_string());
        }
    }
    bits.join(", ")
}

/// Run the annotation flags clause.
pub(crate) fn annotation_flags_rules(document: &Document) -> Vec<Finding> {
    let Ok(pages) = document.pages() else {
        return Vec::new();
    };
    let mut findings = Vec::new();
    let mut seen = BTreeSet::new();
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
                && !seen.insert(*id)
            {
                continue;
            }
            let Some(annot) = resolve_dict(document, item) else {
                continue;
            };
            let Some(raw) = annot.get(b"F") else {
                continue;
            };
            let Some(Object::Integer(flags)) = resolve(document, raw) else {
                continue;
            };
            if flags & !DEFINED_BITS == 0 {
                continue;
            }
            let where_ = format!("page {page_index} annotation {annot_index}");
            push(
                &mut findings,
                &where_,
                format!(
                    "/F={flags} sets reserved bit(s) {}; ISO 32000-2 Table 167 defines only bits 1–10",
                    reserved_bits(flags)
                ),
            );
        }
    }
    findings
}
