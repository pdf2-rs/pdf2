//! PDF 2.0 annotation reply relation clause (ISO 32000-2 §12.5.3, Table 166).
//!
//! An annotation's `/IRT` reply target shall be an indirect reference to an
//! annotation, and its `/RT` relation name, when present, shall be `/R`
//! (reply) or `/G` (grouped).

use pdf2::{Document, Object};
use std::collections::BTreeSet;

use super::{MAX_ANNOTATIONS, resolve, resolve_dict, resolve_name};
use crate::validate::Finding;

/// Run the annotation reply-relation clause for PDF/A-2/3/4.
pub(crate) fn annotation_reply_rules(document: &Document, part: &[u8]) -> Vec<Finding> {
    if part == b"1" {
        return Vec::new();
    }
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
            let Some(irt) = annot.get(b"IRT") else {
                continue;
            };
            let where_ = format!("page {page_index} annotation {annot_index}");
            let target_ok =
                matches!(irt, Object::Reference(id) if document.get_object(*id).is_ok());
            if !target_ok {
                findings.push(Finding {
                    check: "pdf2-annotation-reply",
                    clause: "12.5.3",
                    detail: format!(
                        "{where_}: /IRT does not reference an annotation, which PDF 2.0 requires"
                    ),
                });
            }
            if let Some(rt) = annot.get(b"RT") {
                let kind = resolve_name(document, rt);
                if !matches!(kind.as_deref(), Some(b"R" | b"G")) {
                    let shown = kind.map_or_else(
                        || "not a name".to_owned(),
                        |name| format!("/{}", String::from_utf8_lossy(&name)),
                    );
                    findings.push(Finding {
                        check: "pdf2-annotation-reply",
                        clause: "12.5.3",
                        detail: format!("{where_}: /RT is {shown}; PDF 2.0 allows only /R or /G"),
                    });
                }
            }
        }
    }
    findings
}
